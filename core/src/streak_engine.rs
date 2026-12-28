use std::collections::BTreeMap;

use crate::models::{
    Occurrence, OccurrenceStatus, RecurrencePattern, Schedule, StreakInfo, StreakPeriod,
};

const MAX_FREEZES: u32 = 2;
const FREEZE_EARN_EVERY: u32 = 7;

/// Compute full streak & consistency score directly from a schedule's occurrences.
/// Logs/occurrences are the single source of truth; streaks can always be recomputed.
pub fn compute_streak(schedule: &Schedule, occurrences: &[Occurrence]) -> StreakInfo {
    let mut relevant: Vec<&Occurrence> = occurrences
        .iter()
        .filter(|o| o.schedule_id == schedule.id)
        .collect();
    relevant.sort_by(|a, b| a.start_utc.cmp(&b.start_utc));

    let is_hourly_or_multi = matches!(
        schedule.rule.pattern,
        RecurrencePattern::EveryNMinutes { .. } | RecurrencePattern::SpecificTimesDaily { .. }
    );
    let is_quota = matches!(
        schedule.rule.pattern,
        RecurrencePattern::QuotaPerPeriod { .. }
    );

    // Group outcomes into ordered evaluation units (success, missed, skip, pending)
    let outcomes = if is_hourly_or_multi {
        let mut by_day: BTreeMap<String, Vec<&Occurrence>> = BTreeMap::new();
        for o in relevant {
            by_day.entry(o.logical_date.clone()).or_default().push(o);
        }
        let threshold = f64::from(schedule.rule.daily_success_threshold_pct) / 100.0;
        let mut units = Vec::new();
        for (date, items) in by_day {
            let mut completed = 0u32;
            let mut missed = 0u32;
            let mut skipped = 0u32;
            let mut pending = 0u32;
            for item in &items {
                match item.status {
                    OccurrenceStatus::Completed => completed += 1,
                    OccurrenceStatus::Missed => missed += 1,
                    OccurrenceStatus::Skipped => skipped += 1,
                    OccurrenceStatus::Pending | OccurrenceStatus::Partial => pending += 1,
                }
            }
            let denom = completed + missed + pending;
            if skipped > 0 && denom == 0 {
                units.push((date, OccurrenceStatus::Skipped));
            } else if denom == 0 {
                continue;
            } else if f64::from(completed) / f64::from(denom) >= threshold {
                units.push((date, OccurrenceStatus::Completed));
            } else if pending > 0 && missed == 0 {
                units.push((date, OccurrenceStatus::Pending));
            } else {
                units.push((date, OccurrenceStatus::Missed));
            }
        }
        units
    } else if is_quota {
        // Count per logical day; quota fulfillment is tracked against completed counts.
        let mut units = Vec::new();
        for o in relevant {
            units.push((o.logical_date.clone(), o.status));
        }
        units
    } else {
        relevant
            .into_iter()
            .map(|o| (o.logical_date.clone(), o.status))
            .collect()
    };

    let mut current_streak: u32 = 0;
    let mut best_streak: u32 = 0;
    let mut freezes_available: u32 = 0;
    let mut freezes_used_total: u32 = 0;
    let mut last_freeze_used_date: Option<String> = None;
    let mut success_since_freeze: u32 = 0;

    let mut total_completed: u32 = 0;
    let mut total_missed: u32 = 0;
    let mut total_skipped: u32 = 0;

    // Exponentially weighted consistency score (0..100).
    // Recent events weigh more heavily so a single miss does not wipe out progress.
    let mut score: f64 = 0.0;
    let alpha_gain: f64 = 0.14;
    let alpha_loss: f64 = 0.12;

    let mut history: Vec<StreakPeriod> = Vec::new();
    let mut active_start: Option<String> = None;
    let mut active_end: Option<String> = None;

    for (date, status) in outcomes {
        match status {
            OccurrenceStatus::Completed => {
                total_completed += 1;
                current_streak += 1;
                success_since_freeze += 1;
                if success_since_freeze >= FREEZE_EARN_EVERY && freezes_available < MAX_FREEZES {
                    freezes_available += 1;
                    success_since_freeze = 0;
                }
                if current_streak > best_streak {
                    best_streak = current_streak;
                }
                if active_start.is_none() {
                    active_start = Some(date.clone());
                }
                active_end = Some(date);
                score = score + alpha_gain * (100.0 - score);
            }
            OccurrenceStatus::Partial => {
                // Partial progress counts as a soft positive on consistency without advancing/breaking streak.
                score = score + (alpha_gain * 0.4) * (100.0 - score);
            }
            OccurrenceStatus::Skipped => {
                // Intentional skip neither increments nor breaks streak.
                total_skipped += 1;
            }
            OccurrenceStatus::Missed => {
                total_missed += 1;
                if freezes_available > 0 && current_streak > 0 {
                    freezes_available -= 1;
                    freezes_used_total += 1;
                    last_freeze_used_date = Some(date);
                    // Small score dip even when frozen, streak preserved.
                    score *= 1.0 - (alpha_loss * 0.35);
                } else {
                    if let (Some(s), Some(e)) = (active_start.take(), active_end.take()) {
                        if current_streak > 0 {
                            history.push(StreakPeriod {
                                start_date: s,
                                end_date: e,
                                length: current_streak,
                            });
                        }
                    }
                    current_streak = 0;
                    success_since_freeze = 0;
                    score *= 1.0 - alpha_loss;
                }
            }
            OccurrenceStatus::Pending => {
                // Pending occurrences do not alter streak yet.
            }
        }
    }

    if let (Some(s), Some(e)) = (active_start, active_end) {
        if current_streak > 0 {
            history.push(StreakPeriod {
                start_date: s,
                end_date: e,
                length: current_streak,
            });
        }
    }

    let rounded_score = (score.clamp(0.0, 100.0) * 10.0).round() / 10.0;

    StreakInfo {
        schedule_id: schedule.id.clone(),
        current_streak,
        best_streak,
        freezes_available,
        freezes_used_total,
        last_freeze_used_date,
        consistency_score: rounded_score,
        total_completed,
        total_missed,
        total_skipped,
        history,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Priority, RecurrenceRule, ScheduleStatus, TargetSpec, TimeOfDay};

    fn test_schedule(pattern: RecurrencePattern) -> Schedule {
        Schedule {
            id: "s1".to_string(),
            name: "Workout".to_string(),
            description: String::new(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern,
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 0,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::AtTime,
            },
            reminders: Vec::new(),
            start_date: "2026-01-01".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: "2026-01-01T00:00:00Z".to_string(),
            updated_at_utc: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    fn occ(date: &str, hour: &str, status: OccurrenceStatus) -> Occurrence {
        Occurrence {
            id: format!("{date}_{hour}"),
            schedule_id: "s1".to_string(),
            rule_version: 1,
            start_utc: format!("{date}T{hour}:00:00Z"),
            end_utc: format!("{date}T{hour}:59:00Z"),
            logical_date: date.to_string(),
            status,
            recorded_value: None,
            note: String::new(),
            rescheduled_from_utc: None,
            is_skipped_reason: None,
            completed_at_utc: None,
        }
    }

    #[test]
    fn streak_does_not_break_on_non_scheduled_days_and_skips_are_neutral() {
        let s = test_schedule(RecurrencePattern::EveryNDays {
            interval_days: 3,
            at_time: TimeOfDay { hour: 6, minute: 0 },
        });
        let occs = vec![
            occ("2026-01-01", "06", OccurrenceStatus::Completed),
            occ("2026-01-04", "06", OccurrenceStatus::Skipped),
            occ("2026-01-07", "06", OccurrenceStatus::Completed),
        ];
        let info = compute_streak(&s, &occs);
        assert_eq!(info.current_streak, 2);
        assert_eq!(info.total_skipped, 1);
        assert_eq!(info.total_completed, 2);
    }

    #[test]
    fn freeze_earned_after_7_and_auto_consumed_on_miss() {
        let s = test_schedule(RecurrencePattern::EveryNDays {
            interval_days: 1,
            at_time: TimeOfDay { hour: 6, minute: 0 },
        });
        let mut occs = Vec::new();
        for d in 1..=7 {
            occs.push(occ(
                &format!("2026-01-{d:02}"),
                "06",
                OccurrenceStatus::Completed,
            ));
        }
        occs.push(occ("2026-01-08", "06", OccurrenceStatus::Missed));
        occs.push(occ("2026-01-09", "06", OccurrenceStatus::Completed));

        let info = compute_streak(&s, &occs);
        assert_eq!(info.current_streak, 8);
        assert_eq!(info.freezes_used_total, 1);
        assert_eq!(info.freezes_available, 0);
        assert_eq!(info.last_freeze_used_date.as_deref(), Some("2026-01-08"));
        assert!(info.consistency_score > 50.0);
    }

    #[test]
    fn hourly_streak_uses_80_percent_threshold() {
        let s = test_schedule(RecurrencePattern::EveryNMinutes {
            interval_minutes: 120,
            active_start: TimeOfDay { hour: 8, minute: 0 },
            active_end: TimeOfDay {
                hour: 16,
                minute: 0,
            },
        });
        // 5 slots/day: 4 completed = 80% => day succeeds!
        let occs = vec![
            occ("2026-01-01", "08", OccurrenceStatus::Completed),
            occ("2026-01-01", "10", OccurrenceStatus::Completed),
            occ("2026-01-01", "12", OccurrenceStatus::Completed),
            occ("2026-01-01", "14", OccurrenceStatus::Completed),
            occ("2026-01-01", "16", OccurrenceStatus::Missed),
        ];
        let info = compute_streak(&s, &occs);
        assert_eq!(info.current_streak, 1);
    }
}
