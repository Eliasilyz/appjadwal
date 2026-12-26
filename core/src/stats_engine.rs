use std::collections::BTreeMap;

use crate::models::{
    HeatmapDay, HourStat, Occurrence, OccurrenceStatus, StatsSummary, Weekday, WeekdayStat,
};
use crate::schedule_engine::{parse_timestamp, resolve_timezone};

pub fn compute_heatmap(
    occurrences: &[Occurrence],
    start_date: &str,
    end_date: &str,
) -> Vec<HeatmapDay> {
    let mut map: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    for occ in occurrences {
        if occ.logical_date.as_str() < start_date || occ.logical_date.as_str() > end_date {
            continue;
        }
        if occ.status == OccurrenceStatus::Skipped {
            continue;
        }
        let entry = map.entry(occ.logical_date.clone()).or_insert((0, 0));
        entry.1 += 1;
        if occ.status == OccurrenceStatus::Completed {
            entry.0 += 1;
        }
    }
    map.into_iter()
        .map(|(date, (completed, total))| {
            let ratio = if total == 0 {
                0.0
            } else {
                f64::from(completed) / f64::from(total)
            };
            HeatmapDay {
                date,
                completed,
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

        if let Ok(ts) = parse_timestamp(&occ.start_utc) {
            let z = ts.to_zoned(tz.clone());
            let h = usize::try_from(z.hour().max(0)).unwrap_or(0).min(23);
            hour_buckets[h].1 += 1;
            if occ.status == OccurrenceStatus::Completed {
                hour_buckets[h].0 += 1;
            }
            let wd = Weekday::from_jiff(z.weekday());
            let wd_idx = usize::from(wd.to_one_based_number() - 1);
            weekday_buckets[wd_idx].1 += 1;
            if occ.status == OccurrenceStatus::Completed {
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
    let previous_period_rate_pct = if prev_denom == 0 {
        0.0
    } else {
        round1((f64::from(prev_completed) / f64::from(prev_denom)) * 100.0)
    };
    let delta_pct = round1(completion_rate_pct - previous_period_rate_pct);

    let mut by_hour = Vec::with_capacity(24);
    let mut best_hour: Option<(u8, f64, u32)> = None;
    for (h, (c, t)) in hour_buckets.iter().enumerate() {
        let rate = if *t == 0 {
            0.0
        } else {
            round1((f64::from(*c) / f64::from(*t)) * 100.0)
        };
        if *t > 0 {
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
        if t > 0 {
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
        best_weekday: best_weekday.map(|(w, _, _)| w),
        by_hour,
        by_weekday,
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}
