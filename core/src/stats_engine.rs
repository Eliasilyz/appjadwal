use std::collections::BTreeMap;

use crate::models::{
    HeatmapDay, HourStat, Occurrence, OccurrenceStatus, StatsSummary, Weekday, WeekdayStat,
};
use crate::schedule_engine::{parse_date, parse_timestamp, resolve_timezone};

/// Minimum number of non-skipped, non-pending occurrences required before
/// declaring a "Most Consistent Hour" or "Most Consistent Day".
pub const MIN_SAMPLES_FOR_BEST: u32 = 3;

pub fn compute_heatmap(
    occurrences: &[Occurrence],
    start_date: &str,
    end_date: &str,
) -> Vec<HeatmapDay> {
    // (completed, missed, pending, total)
    let mut map: BTreeMap<String, (u32, u32, u32, u32)> = BTreeMap::new();
    for occ in occurrences {
        if occ.logical_date.as_str() < start_date || occ.logical_date.as_str() > end_date {
            continue;
        }
        if occ.status == OccurrenceStatus::Skipped {
            continue;
        }
        let entry = map.entry(occ.logical_date.clone()).or_insert((0, 0, 0, 0));
        entry.3 += 1;
        match occ.status {
            OccurrenceStatus::Completed => entry.0 += 1,
            OccurrenceStatus::Missed => entry.1 += 1,
            OccurrenceStatus::Pending | OccurrenceStatus::Partial => entry.2 += 1,
            OccurrenceStatus::Skipped => {}
        }
    }
    map.into_iter()
        .map(|(date, (completed, missed, pending, total))| {
            let ratio = if total == 0 {
                0.0
            } else {
                f64::from(completed) / f64::from(total)
            };
            HeatmapDay {
                date,
                completed,
                missed,
                pending,
                total,
                ratio,
            }
        })
        .collect()
}

pub fn compute_stats_summary(
    period_label: &str,
    current_occurrences: &[Occurrence],
    previous_occurrences: &[Occurrence],
    timezone: &str,
) -> StatsSummary {
    let tz = resolve_timezone(timezone, "UTC");
    let mut completed_count = 0u32;
    let mut partial_count = 0u32;
    let mut skipped_count = 0u32;
    let mut missed_count = 0u32;

    let mut hour_buckets = [(0u32, 0u32); 24];
    let mut weekday_buckets = [(0u32, 0u32); 7];

    for occ in current_occurrences {
        match occ.status {
            OccurrenceStatus::Completed => completed_count += 1,
            OccurrenceStatus::Partial => partial_count += 1,
            OccurrenceStatus::Skipped => skipped_count += 1,
            OccurrenceStatus::Missed => missed_count += 1,
            OccurrenceStatus::Pending => {}
        }

        if occ.status == OccurrenceStatus::Skipped || occ.status == OccurrenceStatus::Pending {
            continue;
        }

        let is_completed = occ.status == OccurrenceStatus::Completed;

        // Bucket hour using actual completion time in local TZ (falling back to start_utc for
        // non-completed or legacy rows lacking completed_at_utc).
        let hour_source = occ
            .completed_at_utc
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&occ.start_utc);
        if let Ok(ts) = parse_timestamp(hour_source) {
            let z = ts.to_zoned(tz.clone());
            let h = usize::try_from(z.hour().max(0)).unwrap_or(0).min(23);
            hour_buckets[h].1 += 1;
            if is_completed {
                hour_buckets[h].0 += 1;
            }
        }

        // Bucket weekday using logical_date (already in local TZ respecting day_start_hour).
        let weekday_opt = parse_date(&occ.logical_date)
            .ok()
            .map(|d| Weekday::from_jiff(d.weekday()))
            .or_else(|| {
                parse_timestamp(&occ.start_utc)
                    .ok()
                    .map(|ts| Weekday::from_jiff(ts.to_zoned(tz.clone()).weekday()))
            });
        if let Some(wd) = weekday_opt {
            let wd_idx = usize::from(wd.to_one_based_number() - 1);
            weekday_buckets[wd_idx].1 += 1;
            if is_completed {
                weekday_buckets[wd_idx].0 += 1;
            }
        }
    }

    let denom = completed_count + partial_count + missed_count;
    let completion_rate_pct = if denom == 0 {
        0.0
    } else {
        round1((f64::from(completed_count) / f64::from(denom)) * 100.0)
    };

    let prev_completed = previous_occurrences
        .iter()
        .filter(|o| o.status == OccurrenceStatus::Completed)
        .count() as u32;
    let prev_denom = previous_occurrences
        .iter()
        .filter(|o| {
            matches!(
                o.status,
                OccurrenceStatus::Completed | OccurrenceStatus::Partial | OccurrenceStatus::Missed
            )
        })
        .count() as u32;
    let (previous_period_rate_pct, delta_pct) = if prev_denom == 0 {
        (None, None)
    } else {
        let prev_rate = round1((f64::from(prev_completed) / f64::from(prev_denom)) * 100.0);
        (
            Some(prev_rate),
            Some(round1(completion_rate_pct - prev_rate)),
        )
    };

    let mut by_hour = Vec::with_capacity(24);
    let mut best_hour: Option<(u8, f64, u32)> = None;
    for (h, (c, t)) in hour_buckets.iter().enumerate() {
        let rate = if *t == 0 {
            0.0
        } else {
            round1((f64::from(*c) / f64::from(*t)) * 100.0)
        };
        if *t >= MIN_SAMPLES_FOR_BEST {
            match best_hour {
                None => best_hour = Some((u8::try_from(h).unwrap_or(0), rate, *t)),
                Some((_, best_r, best_t))
                    if rate > best_r || ((rate - best_r).abs() < f64::EPSILON && *t > best_t) =>
                {
                    best_hour = Some((u8::try_from(h).unwrap_or(0), rate, *t));
                }
                _ => {}
            }
        }
        by_hour.push(HourStat {
            hour: u8::try_from(h).unwrap_or(0),
            completed: *c,
            total: *t,
            rate_pct: rate,
        });
    }

    let weekdays = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];
    let mut by_weekday = Vec::with_capacity(7);
    let mut best_weekday: Option<(Weekday, f64, u32)> = None;
    for (idx, wd) in weekdays.iter().enumerate() {
        let (c, t) = weekday_buckets[idx];
        let rate = if t == 0 {
            0.0
        } else {
            round1((f64::from(c) / f64::from(t)) * 100.0)
        };
        if t >= MIN_SAMPLES_FOR_BEST {
            match best_weekday {
                None => best_weekday = Some((*wd, rate, t)),
                Some((_, best_r, best_t))
                    if rate > best_r || ((rate - best_r).abs() < f64::EPSILON && t > best_t) =>
                {
                    best_weekday = Some((*wd, rate, t));
                }
                _ => {}
            }
        }
        by_weekday.push(WeekdayStat {
            weekday: *wd,
            completed: c,
            total: t,
            rate_pct: rate,
        });
    }

    StatsSummary {
        period_label: period_label.to_string(),
        total_occurrences: current_occurrences.len() as u32,
        completed_count,
        partial_count,
        skipped_count,
        missed_count,
        completion_rate_pct,
        previous_period_rate_pct,
        delta_pct,
        best_hour: best_hour.map(|(h, _, _)| h),
        best_hour_samples: best_hour.map(|(_, _, n)| n).unwrap_or(0),
        best_weekday: best_weekday.map(|(w, _, _)| w),
        best_weekday_samples: best_weekday.map(|(_, _, n)| n).unwrap_or(0),
        by_hour,
        by_weekday,
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_occ(
        id: &str,
        start_utc: &str,
        logical_date: &str,
        status: OccurrenceStatus,
    ) -> Occurrence {
        Occurrence {
            id: id.to_string(),
            schedule_id: "s1".to_string(),
            rule_version: 1,
            start_utc: start_utc.to_string(),
            end_utc: start_utc.to_string(),
            logical_date: logical_date.to_string(),
            status,
            recorded_value: None,
            note: String::new(),
            rescheduled_from_utc: None,
            is_skipped_reason: None,
            completed_at_utc: None,
        }
    }

    #[test]
    fn most_consistent_hour_converts_utc_to_local_timezone() {
        // 16:00 UTC == 23:00 WIB (Asia/Jakarta, UTC+7)
        let occs = vec![
            make_occ(
                "1",
                "2026-12-21T16:00:00Z",
                "2026-12-21",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "2",
                "2026-12-22T16:00:00Z",
                "2026-12-22",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "3",
                "2026-12-23T16:00:00Z",
                "2026-12-23",
                OccurrenceStatus::Completed,
            ),
        ];
        let stats = compute_stats_summary("Last 30 days", &occs, &[], "Asia/Jakarta");
        assert_eq!(stats.best_hour, Some(23));
        assert_eq!(stats.best_hour_samples, 3);
        assert_eq!(stats.by_hour[23].completed, 3);
        assert_eq!(stats.by_hour[16].total, 0);
    }

    #[test]
    fn previous_period_empty_returns_none_delta() {
        let cur = vec![
            make_occ(
                "1",
                "2026-12-21T08:00:00Z",
                "2026-12-21",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "2",
                "2026-12-22T08:00:00Z",
                "2026-12-22",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "3",
                "2026-12-23T08:00:00Z",
                "2026-12-23",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "4",
                "2026-12-24T08:00:00Z",
                "2026-12-24",
                OccurrenceStatus::Missed,
            ),
        ];
        let stats = compute_stats_summary("Last 30 days", &cur, &[], "UTC");
        assert_eq!(stats.completion_rate_pct, 75.0);
        assert_eq!(stats.previous_period_rate_pct, None);
        assert_eq!(stats.delta_pct, None);
    }

    #[test]
    fn best_hour_and_day_require_at_least_3_samples() {
        let occs = vec![
            make_occ(
                "1",
                "2026-12-21T09:00:00Z",
                "2026-12-21",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "2",
                "2026-12-22T09:00:00Z",
                "2026-12-22",
                OccurrenceStatus::Completed,
            ),
        ];
        let stats = compute_stats_summary("Last 30 days", &occs, &[], "UTC");
        assert_eq!(stats.best_hour, None);
        assert_eq!(stats.best_weekday, None);

        // Weekday with 0 scheduled occurrences remains total = 0
        let sunday = stats
            .by_weekday
            .iter()
            .find(|w| w.weekday == Weekday::Sunday)
            .expect("sunday stat");
        assert_eq!(sunday.total, 0);
    }

    #[test]
    fn heatmap_tracks_missed_pending_and_equal_ratio_for_1_of_1_and_2_of_2() {
        let occs = vec![
            make_occ(
                "a",
                "2026-12-20T08:00:00Z",
                "2026-12-20",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "b1",
                "2026-12-21T08:00:00Z",
                "2026-12-21",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "b2",
                "2026-12-21T18:00:00Z",
                "2026-12-21",
                OccurrenceStatus::Completed,
            ),
            make_occ(
                "c",
                "2026-12-22T08:00:00Z",
                "2026-12-22",
                OccurrenceStatus::Missed,
            ),
            make_occ(
                "d",
                "2026-12-29T08:00:00Z",
                "2026-12-29",
                OccurrenceStatus::Pending,
            ),
        ];
        let hm = compute_heatmap(&occs, "2026-12-20", "2026-12-30");
        let d20 = hm.iter().find(|d| d.date == "2026-12-20").expect("d20");
        let d21 = hm.iter().find(|d| d.date == "2026-12-21").expect("d21");
        let d22 = hm.iter().find(|d| d.date == "2026-12-22").expect("d22");
        let d29 = hm.iter().find(|d| d.date == "2026-12-29").expect("d29");

        assert!((d20.ratio - 1.0).abs() < f64::EPSILON);
        assert!((d21.ratio - 1.0).abs() < f64::EPSILON);
        assert!((d20.ratio - d21.ratio).abs() < f64::EPSILON);
        assert_eq!(d22.missed, 1);
        assert_eq!(d29.pending, 1);
    }

    #[test]
    fn most_consistent_hour_uses_completion_time_not_deadline_hour() {
        // Scheduled at 23:00 WIB (16:00 UTC), actually completed at 09:00 WIB (02:00 UTC).
        let mut o1 = make_occ(
            "1",
            "2026-12-21T16:00:00Z",
            "2026-12-21",
            OccurrenceStatus::Completed,
        );
        o1.completed_at_utc = Some("2026-12-21T02:00:00Z".to_string());
        let mut o2 = make_occ(
            "2",
            "2026-12-22T16:00:00Z",
            "2026-12-22",
            OccurrenceStatus::Completed,
        );
        o2.completed_at_utc = Some("2026-12-22T02:15:00Z".to_string());
        let mut o3 = make_occ(
            "3",
            "2026-12-23T16:00:00Z",
            "2026-12-23",
            OccurrenceStatus::Completed,
        );
        o3.completed_at_utc = Some("2026-12-23T02:45:00Z".to_string());

        let stats = compute_stats_summary("Last 30 days", &[o1, o2, o3], &[], "Asia/Jakarta");
        assert_eq!(stats.best_hour, Some(9));
        assert_eq!(stats.best_hour_samples, 3);
        assert_eq!(stats.by_hour[23].total, 0);
    }
}
