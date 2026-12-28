use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, Zoned};
use std::collections::HashSet;

use crate::error::{CoreError, CoreResult};
use crate::models::{
    ConflictWarning, MonthlyPattern, Occurrence, OccurrenceStatus, QuotaPeriod, RecurrencePattern,
    RecurrenceRule, Schedule, ScheduleException, SchedulePreview, TimeMode, TimeOfDay, Weekday,
};

pub fn resolve_timezone(tz_id: &str, fallback_tz: &str) -> TimeZone {
    let candidate = if !tz_id.trim().is_empty() {
        tz_id.trim()
    } else if !fallback_tz.trim().is_empty() {
        fallback_tz.trim()
    } else {
        "UTC"
    };

    TimeZone::get(candidate).unwrap_or(TimeZone::UTC)
}

pub fn parse_date(date_str: &str) -> CoreResult<Date> {
    date_str
        .trim()
        .parse::<Date>()
        .map_err(|e| CoreError::DateTime {
            detail: format!("Invalid date '{date_str}': {e}"),
        })
}

pub fn parse_timestamp(ts_str: &str) -> CoreResult<Timestamp> {
    ts_str
        .trim()
        .parse::<Timestamp>()
        .map_err(|e| CoreError::DateTime {
            detail: format!("Invalid timestamp '{ts_str}': {e}"),
        })
}

pub fn to_logical_date(zoned: &Zoned, day_start_hour: u8) -> Date {
    let date = zoned.date();
    let hour = zoned.hour();
    if day_start_hour > 0 && hour < i8::try_from(day_start_hour).unwrap_or(0) {
        date.yesterday().unwrap_or(date)
    } else {
        date
    }
}

pub fn build_zoned_safe(date: Date, time_of_day: &TimeOfDay, tz: &TimeZone) -> CoreResult<Zoned> {
    let hour = i8::try_from(time_of_day.hour.min(23)).unwrap_or(0);
    let minute = i8::try_from(time_of_day.minute.min(59)).unwrap_or(0);
    let time = Time::new(hour, minute, 0, 0)?;
    let dt = DateTime::from_parts(date, time);
    // jiff resolves DST gaps/folds deterministically via Compatible disambiguation.
    dt.to_zoned(tz.clone()).map_err(|e| CoreError::DateTime {
        detail: format!("Failed to resolve local time {dt} in timezone: {e}"),
    })
}

fn ordinal_suffix(n: i8) -> String {
    if n == -1 {
        return "last".to_string();
    }
    let abs = n.abs();
    let suffix = match abs % 100 {
        11..=13 => "th",
        _ => match abs % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    };
    format!("{abs}{suffix}")
}

fn month_name(month: u8) -> &'static str {
    match month {
        1 => "January",
        2 => "February",
        3 => "March",
        4 => "April",
        5 => "May",
        6 => "June",
        7 => "July",
        8 => "August",
        9 => "September",
        10 => "October",
        11 => "November",
        12 => "December",
        _ => "Unknown",
    }
}

pub fn format_rule_summary(rule: &RecurrenceRule) -> String {
    match &rule.pattern {
        RecurrencePattern::Once => "Once only".to_string(),
        RecurrencePattern::EveryNMinutes {
            interval_minutes,
            active_start,
            active_end,
        } => {
            if *interval_minutes >= 60 && interval_minutes % 60 == 0 {
                let hours = interval_minutes / 60;
                if hours == 1 {
                    format!(
                        "Every hour between {} and {}",
                        active_start.format_hm(),
                        active_end.format_hm()
                    )
                } else {
                    format!(
                        "Every {hours} hours between {} and {}",
                        active_start.format_hm(),
                        active_end.format_hm()
                    )
                }
            } else {
                format!(
                    "Every {interval_minutes} minutes between {} and {}",
                    active_start.format_hm(),
                    active_end.format_hm()
                )
            }
        }
        RecurrencePattern::EveryNDays {
            interval_days,
            at_time,
        } => {
            let suffix = if rule.relative_to_last_completion {
                " after completion"
            } else {
                ""
            };
            let time_phrase = match rule.time_mode {
                TimeMode::ByTime => format!("· by {}", at_time.format_hm()),
                TimeMode::AtTime => format!("at {}", at_time.format_hm()),
            };
            if *interval_days == 1 {
                format!("Every day {time_phrase}{suffix}")
            } else {
                format!("Every {interval_days} days {time_phrase}{suffix}")
            }
        }
        RecurrencePattern::EveryNWeeks {
            interval_weeks,
            weekdays,
            at_time,
        } => {
            let days = if weekdays.is_empty() {
                "no days selected".to_string()
            } else {
                weekdays
                    .iter()
                    .map(|d| d.short_name())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            if *interval_weeks == 1 {
                format!("Every week on {days} at {}", at_time.format_hm())
            } else {
                format!(
                    "Every {interval_weeks} weeks on {days} at {}",
                    at_time.format_hm()
                )
            }
        }
        RecurrencePattern::EveryNMonths {
            interval_months,
            pattern,
            at_time,
        } => {
            let pat_str = match pattern {
                MonthlyPattern::DayOfMonth { day } => format!("day {day}"),
                MonthlyPattern::LastDayOfMonth => "the last day".to_string(),
                MonthlyPattern::NthWeekday { nth, weekday } => {
                    format!("the {} {}", ordinal_suffix(*nth), weekday.full_name())
                }
            };
            if *interval_months == 1 {
                format!("Every month on {pat_str} at {}", at_time.format_hm())
            } else {
                format!(
                    "Every {interval_months} months on {pat_str} at {}",
                    at_time.format_hm()
                )
            }
        }
        RecurrencePattern::Yearly {
            month,
            day,
            at_time,
        } => format!(
            "Yearly on {} {day} at {}",
            month_name(*month),
            at_time.format_hm()
        ),
        RecurrencePattern::QuotaPerPeriod {
            count,
            period,
            at_time,
        } => {
            let period_str = match period {
                QuotaPeriod::Day => "day",
                QuotaPeriod::Week => "week",
                QuotaPeriod::Month => "month",
            };
            let times_word = if *count == 1 { "time" } else { "times" };
            format!(
                "{count} {times_word} per {period_str} (flexible, reminder at {})",
                at_time.format_hm()
            )
        }
        RecurrencePattern::SpecificTimesDaily { times } => {
            let list = times
                .iter()
                .map(TimeOfDay::format_hm)
                .collect::<Vec<_>>()
                .join(", ");
            format!("Daily at {list}")
        }
        RecurrencePattern::CustomCycle { phases, at_time } => {
            let desc = phases
                .iter()
                .map(|p| {
                    let day_word = if p.days == 1 { "day" } else { "days" };
                    format!("{} {day_word} {}", p.days, p.label)
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("Custom cycle: {desc} at {}", at_time.format_hm())
        }
        RecurrencePattern::AfterCompletionDays {
            interval_days,
            at_time,
        } => {
            let day_word = if *interval_days == 1 { "day" } else { "days" };
            format!(
                "{interval_days} {day_word} after last completion at {}",
                at_time.format_hm()
            )
        }
    }
}

pub fn validate_rule(rule: &RecurrenceRule) -> CoreResult<()> {
    if rule.daily_success_threshold_pct == 0 || rule.daily_success_threshold_pct > 100 {
        return Err(CoreError::InvalidInput {
            detail: "Daily success threshold must be between 1 and 100.".to_string(),
        });
    }
    match &rule.pattern {
        RecurrencePattern::Once => Ok(()),
        RecurrencePattern::EveryNMinutes {
            interval_minutes,
            active_start,
            active_end,
        } => {
            if *interval_minutes == 0 {
                return Err(CoreError::InvalidInput {
                    detail: "Interval minutes must be greater than 0.".to_string(),
                });
            }
            if active_start.to_minutes() > active_end.to_minutes() {
                return Err(CoreError::InvalidInput {
                    detail: "Active window start time must be before or equal to end time."
                        .to_string(),
                });
            }
            Ok(())
        }
        RecurrencePattern::EveryNDays { interval_days, .. }
        | RecurrencePattern::AfterCompletionDays { interval_days, .. } => {
            if *interval_days == 0 {
                return Err(CoreError::InvalidInput {
                    detail: "Interval days must be greater than 0.".to_string(),
                });
            }
            Ok(())
        }
        RecurrencePattern::EveryNWeeks {
            interval_weeks,
            weekdays,
            ..
        } => {
            if *interval_weeks == 0 {
                return Err(CoreError::InvalidInput {
                    detail: "Interval weeks must be greater than 0.".to_string(),
                });
            }
            if weekdays.is_empty() {
                return Err(CoreError::InvalidInput {
                    detail: "Select at least one weekday.".to_string(),
                });
            }
            Ok(())
        }
        RecurrencePattern::EveryNMonths {
            interval_months,
            pattern,
            ..
        } => {
            if *interval_months == 0 {
                return Err(CoreError::InvalidInput {
                    detail: "Interval months must be greater than 0.".to_string(),
                });
            }
            match pattern {
                MonthlyPattern::DayOfMonth { day } if *day == 0 || *day > 31 => {
                    Err(CoreError::InvalidInput {
                        detail: "Day of month must be between 1 and 31.".to_string(),
                    })
                }
                MonthlyPattern::NthWeekday { nth, .. } if *nth == 0 || *nth < -1 || *nth > 5 => {
                    Err(CoreError::InvalidInput {
                        detail: "Nth weekday must be 1..5 or -1 (last).".to_string(),
                    })
                }
                _ => Ok(()),
            }
        }
        RecurrencePattern::Yearly { month, day, .. } => {
            if *month == 0 || *month > 12 {
                return Err(CoreError::InvalidInput {
                    detail: "Month must be between 1 and 12.".to_string(),
                });
            }
            if *day == 0 || *day > 31 {
                return Err(CoreError::InvalidInput {
                    detail: "Day must be between 1 and 31.".to_string(),
                });
            }
            Ok(())
        }
        RecurrencePattern::QuotaPerPeriod { count, .. } => {
            if *count == 0 {
                return Err(CoreError::InvalidInput {
                    detail: "Target count per period must be greater than 0.".to_string(),
                });
            }
            Ok(())
        }
        RecurrencePattern::SpecificTimesDaily { times } => {
            if times.is_empty() {
                return Err(CoreError::InvalidInput {
                    detail: "Provide at least one daily time.".to_string(),
                });
            }
            Ok(())
        }
        RecurrencePattern::CustomCycle { phases, .. } => {
            if phases.is_empty() || phases.iter().all(|p| p.days == 0) {
                return Err(CoreError::InvalidInput {
                    detail: "Custom cycle must have at least one phase with days > 0.".to_string(),
                });
            }
            Ok(())
        }
    }
}

fn days_in_month(year: i16, month: i8) -> i8 {
    let first = Date::new(year, month, 1).unwrap_or(Date::MIN);
    first.days_in_month()
}

fn matches_monthly_pattern(date: Date, pattern: &MonthlyPattern) -> bool {
    let dim = date.days_in_month();
    match pattern {
        MonthlyPattern::DayOfMonth { day } => {
            let target = i8::try_from(*day).unwrap_or(1).min(dim).max(1);
            date.day() == target
        }
        MonthlyPattern::LastDayOfMonth => date.day() == dim,
        MonthlyPattern::NthWeekday { nth, weekday } => {
            if Weekday::from_jiff(date.weekday()) != *weekday {
                return false;
            }
            if *nth == -1 {
                date.day() + 7 > dim
            } else {
                let occurrence_index = ((date.day() - 1) / 7) + 1;
                occurrence_index == *nth
            }
        }
    }
}

fn months_between(start: Date, current: Date) -> i64 {
    (i64::from(current.year()) - i64::from(start.year())) * 12
        + (i64::from(current.month()) - i64::from(start.month()))
}

fn week_start_date(date: Date, week_start: Weekday) -> Date {
    let d_num = i64::from(Weekday::from_jiff(date.weekday()).to_one_based_number());
    let s_num = i64::from(week_start.to_one_based_number());
    let diff = (d_num - s_num + 7) % 7;
    date.checked_sub(Span::new().days(diff)).unwrap_or(date)
}

fn days_between(start: Date, end: Date) -> i64 {
    let span = start.until(end).unwrap_or_default();
    span.get_days().into()
}

fn is_date_excluded(date: Date, schedule_id: &str, exceptions: &[ScheduleException]) -> bool {
    let date_str = date.to_string();
    exceptions.iter().any(|ex| {
        ex.date == date_str
            && match &ex.schedule_id {
                None => true,
                Some(id) => id == schedule_id,
            }
    })
}

fn times_for_date(
    schedule: &Schedule,
    date: Date,
    start_date: Date,
    week_start: Weekday,
    last_completed_date: Option<Date>,
) -> Vec<TimeOfDay> {
    if date < start_date {
        return Vec::new();
    }
    if let Some(ref end_str) = schedule.end_date {
        if let Ok(end_d) = parse_date(end_str) {
            if date > end_d {
                return Vec::new();
            }
        }
    }

    match &schedule.rule.pattern {
        RecurrencePattern::Once => {
            if date == start_date {
                vec![TimeOfDay { hour: 9, minute: 0 }]
            } else {
                Vec::new()
            }
        }
        RecurrencePattern::EveryNMinutes {
            interval_minutes,
            active_start,
            active_end,
        } => {
            let mut result = Vec::new();
            let start_m = active_start.to_minutes();
            let end_m = active_end.to_minutes();
            let step = (*interval_minutes).max(1);
            let mut cur = start_m;
            while cur <= end_m && cur < 24 * 60 {
                result.push(TimeOfDay {
                    hour: u8::try_from(cur / 60).unwrap_or(0),
                    minute: u8::try_from(cur % 60).unwrap_or(0),
                });
                match cur.checked_add(step) {
                    Some(next) if next > cur => cur = next,
                    _ => break,
                }
            }
            result
        }
        RecurrencePattern::EveryNDays {
            interval_days,
            at_time,
        } => {
            let anchor = if schedule.rule.relative_to_last_completion {
                last_completed_date.unwrap_or(start_date)
            } else {
                start_date
            };
            let diff = days_between(anchor, date);
            if diff >= 0 && diff % i64::from((*interval_days).max(1)) == 0 {
                vec![at_time.clone()]
            } else {
                Vec::new()
            }
        }
        RecurrencePattern::AfterCompletionDays {
            interval_days,
            at_time,
        } => {
            if let Some(last) = last_completed_date {
                let target = last
                    .checked_add(Span::new().days(i64::from((*interval_days).max(1))))
                    .unwrap_or(date);
                if date == target {
                    vec![at_time.clone()]
                } else {
                    Vec::new()
                }
            } else if date == start_date {
                vec![at_time.clone()]
            } else {
                Vec::new()
            }
        }
        RecurrencePattern::EveryNWeeks {
            interval_weeks,
            weekdays,
            at_time,
        } => {
            let w_start = week_start_date(start_date, week_start);
            let w_cur = week_start_date(date, week_start);
            let day_diff = days_between(w_start, w_cur);
            if day_diff < 0 {
                return Vec::new();
            }
            let weeks_diff = day_diff / 7;
            let day_match = weekdays.contains(&Weekday::from_jiff(date.weekday()));
            if day_match && weeks_diff % i64::from((*interval_weeks).max(1)) == 0 {
                vec![at_time.clone()]
            } else {
                Vec::new()
            }
        }
        RecurrencePattern::EveryNMonths {
            interval_months,
            pattern,
            at_time,
        } => {
            let m_diff = months_between(start_date, date);
            if m_diff >= 0
                && m_diff % i64::from((*interval_months).max(1)) == 0
                && matches_monthly_pattern(date, pattern)
            {
                vec![at_time.clone()]
            } else {
                Vec::new()
            }
        }
        RecurrencePattern::Yearly {
            month,
            day,
            at_time,
        } => {
            let target_month = i8::try_from(*month).unwrap_or(1).clamp(1, 12);
            let dim = days_in_month(date.year(), target_month);
            let target_day = i8::try_from(*day).unwrap_or(1).min(dim).max(1);
            if date.month() == target_month && date.day() == target_day {
                vec![at_time.clone()]
            } else {
                Vec::new()
            }
        }
        RecurrencePattern::QuotaPerPeriod { at_time, .. } => {
            // Flexible quota schedules appear daily as actionable slots until the period quota is met.
            vec![at_time.clone()]
        }
        RecurrencePattern::SpecificTimesDaily { times } => {
            let mut sorted = times.clone();
            sorted.sort_by_key(TimeOfDay::to_minutes);
            sorted
        }
        RecurrencePattern::CustomCycle { phases, at_time } => {
            let total_cycle_days: i64 = phases.iter().map(|p| i64::from(p.days)).sum();
            if total_cycle_days <= 0 {
                return Vec::new();
            }
            let diff = days_between(start_date, date);
            if diff < 0 {
                return Vec::new();
            }
            let mut pos = diff % total_cycle_days;
            for phase in phases {
                let p_days = i64::from(phase.days);
                if pos < p_days {
                    return if phase.is_active {
                        vec![at_time.clone()]
                    } else {
                        Vec::new()
                    };
                }
                pos -= p_days;
            }
            Vec::new()
        }
    }
}

/// Generate candidate occurrences for a schedule within [range_start_date, range_end_date].
#[allow(clippy::too_many_arguments)]
pub fn generate_occurrences_in_range(
    schedule: &Schedule,
    range_start: Date,
    range_end: Date,
    week_start: Weekday,
    day_start_hour: u8,
    fallback_tz: &str,
    exceptions: &[ScheduleException],
    last_completed_date: Option<Date>,
) -> CoreResult<Vec<Occurrence>> {
    validate_rule(&schedule.rule)?;
    let start_date = parse_date(&schedule.start_date)?;
    let tz = resolve_timezone(&schedule.rule.timezone, fallback_tz);
    let window_mins = if schedule.rule.window_duration_minutes == 0 {
        60
    } else {
        schedule.rule.window_duration_minutes
    };

    let mut out = Vec::new();
    let mut cur = range_start;
    let mut emitted_count: u32 = 0;

    while cur <= range_end {
        if let Some(max_c) = schedule.end_after_count {
            if emitted_count >= max_c {
                break;
            }
        }
        if !is_date_excluded(cur, &schedule.id, exceptions) {
            let times = times_for_date(schedule, cur, start_date, week_start, last_completed_date);
            for t in times {
                if let Some(max_c) = schedule.end_after_count {
                    if emitted_count >= max_c {
                        break;
                    }
                }
                let (start_zoned, end_zoned, logical, det_epoch) = if schedule.rule.time_mode
                    == TimeMode::ByTime
                    && !matches!(
                        schedule.rule.pattern,
                        RecurrencePattern::EveryNMinutes { .. }
                            | RecurrencePattern::SpecificTimesDaily { .. }
                    ) {
                    let day_start = TimeOfDay {
                        hour: day_start_hour.min(23),
                        minute: 0,
                    };
                    let window_start = build_zoned_safe(cur, &day_start, &tz)?;
                    // If deadline hour is earlier than day_start_hour, the deadline falls
                    // after midnight on the next calendar day.
                    let deadline_date = if day_start_hour > 0 && t.hour < day_start_hour {
                        cur.tomorrow().unwrap_or(cur)
                    } else {
                        cur
                    };
                    let deadline = build_zoned_safe(deadline_date, &t, &tz)?;
                    let epoch = deadline.timestamp().as_second();
                    (window_start, deadline, cur, epoch)
                } else {
                    let start_z = build_zoned_safe(cur, &t, &tz)?;
                    let end_z = start_z
                        .checked_add(Span::new().minutes(i64::from(window_mins)))
                        .unwrap_or_else(|_| start_z.clone());
                    let logical_d = to_logical_date(&start_z, day_start_hour);
                    let epoch = start_z.timestamp().as_second();
                    (start_z, end_z, logical_d, epoch)
                };
                let start_utc = start_zoned.timestamp().to_string();
                let end_utc = end_zoned.timestamp().to_string();
                let det_id = format!("{}_{}", schedule.id, det_epoch);
                out.push(Occurrence {
                    id: det_id,
                    schedule_id: schedule.id.clone(),
                    rule_version: schedule.rule_version,
                    start_utc,
                    end_utc,
                    logical_date: logical.to_string(),
                    status: OccurrenceStatus::Pending,
                    recorded_value: None,
                    note: String::new(),
                    rescheduled_from_utc: None,
                    is_skipped_reason: None,
                    completed_at_utc: None,
                });
                emitted_count = emitted_count.saturating_add(1);
            }
        }
        match cur.tomorrow() {
            Ok(next) => cur = next,
            Err(_) => break,
        }
    }

    Ok(out)
}

/// Preview human-readable summary + next N upcoming occurrences for the schedule creator UI.
pub fn preview_schedule(
    schedule: &Schedule,
    from_utc_str: &str,
    count: usize,
    week_start: Weekday,
    day_start_hour: u8,
    fallback_tz: &str,
) -> CoreResult<SchedulePreview> {
    validate_rule(&schedule.rule)?;
    let tz = resolve_timezone(&schedule.rule.timezone, fallback_tz);
    let from_ts = parse_timestamp(from_utc_str)?;
    let from_zoned = from_ts.to_zoned(tz.clone());
    let start_scan = from_zoned.date();
    let end_scan = start_scan
        .checked_add(Span::new().days(400))
        .unwrap_or(start_scan);

    let all = generate_occurrences_in_range(
        schedule,
        start_scan,
        end_scan,
        week_start,
        day_start_hour,
        fallback_tz,
        &[],
        None,
    )?;

    let mut next_utc = Vec::new();
    let mut next_local = Vec::new();
    for occ in all {
        let occ_ts = parse_timestamp(&occ.start_utc)?;
        if occ_ts < from_ts {
            continue;
        }
        let z = occ_ts.to_zoned(tz.clone());
        next_utc.push(occ.start_utc);
        next_local.push(format!("{} {:02}:{:02}", z.date(), z.hour(), z.minute()));
        if next_utc.len() >= count {
            break;
        }
    }

    Ok(SchedulePreview {
        summary_sentence: format_rule_summary(&schedule.rule),
        next_occurrences_utc: next_utc,
        next_occurrences_local: next_local,
    })
}

/// Detect overlapping occurrence windows across distinct schedules.
pub fn detect_conflicts(
    occurrences: &[Occurrence],
    schedule_names: &std::collections::HashMap<String, String>,
) -> Vec<ConflictWarning> {
    let mut parsed: Vec<(&Occurrence, i64, i64)> = occurrences
        .iter()
        .filter(|o| o.status == OccurrenceStatus::Pending)
        .filter_map(|o| {
            let s = parse_timestamp(&o.start_utc).ok()?.as_second();
            let e = parse_timestamp(&o.end_utc).ok()?.as_second();
            Some((o, s, e))
        })
        .collect();
    parsed.sort_by_key(|(_, s, _)| *s);

    let mut warnings = Vec::new();
    let mut seen_pairs: HashSet<(String, String, i64)> = HashSet::new();

    for i in 0..parsed.len() {
        let (a, a_s, a_e) = parsed[i];
        for &(b, b_s, b_e) in parsed.iter().skip(i + 1) {
            if b_s >= a_e {
                break;
            }
            if a.schedule_id == b.schedule_id {
                continue;
            }
            let overlap_s = a_s.max(b_s);
            let overlap_e = a_e.min(b_e);
            if overlap_s < overlap_e {
                let (id1, id2) = if a.schedule_id < b.schedule_id {
                    (a.schedule_id.clone(), b.schedule_id.clone())
                } else {
                    (b.schedule_id.clone(), a.schedule_id.clone())
                };
                if seen_pairs.insert((id1.clone(), id2.clone(), overlap_s)) {
                    let s_ts = Timestamp::from_second(overlap_s).unwrap_or(Timestamp::UNIX_EPOCH);
                    let e_ts = Timestamp::from_second(overlap_e).unwrap_or(Timestamp::UNIX_EPOCH);
                    warnings.push(ConflictWarning {
                        schedule_a_name: schedule_names
                            .get(&a.schedule_id)
                            .cloned()
                            .unwrap_or_else(|| a.schedule_id.clone()),
                        schedule_b_name: schedule_names
                            .get(&b.schedule_id)
                            .cloned()
                            .unwrap_or_else(|| b.schedule_id.clone()),
                        schedule_a_id: a.schedule_id.clone(),
                        schedule_b_id: b.schedule_id.clone(),
                        overlap_start_utc: s_ts.to_string(),
                        overlap_end_utc: e_ts.to_string(),
                    });
                }
            }
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Priority, ScheduleStatus, TargetSpec};

    fn base_schedule(pattern: RecurrencePattern, start_date: &str, tz: &str) -> Schedule {
        Schedule {
            id: "sched-1".to_string(),
            name: "Test".to_string(),
            description: String::new(),
            category: "Health".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#4F46E5".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern,
                timezone: tz.to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 0,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: TimeMode::AtTime,
            },
            reminders: Vec::new(),
            start_date: start_date.to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::Medium,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: "2026-01-01T00:00:00Z".to_string(),
            updated_at_utc: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn every_3_days_at_0600() {
        let s = base_schedule(
            RecurrencePattern::EveryNDays {
                interval_days: 3,
                at_time: TimeOfDay { hour: 6, minute: 0 },
            },
            "2026-01-01",
            "UTC",
        );
        let occs = generate_occurrences_in_range(
            &s,
            "2026-01-01".parse().expect("valid date"),
            "2026-01-10".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        let dates: Vec<_> = occs.iter().map(|o| o.logical_date.as_str()).collect();
        assert_eq!(
            dates,
            vec!["2026-01-01", "2026-01-04", "2026-01-07", "2026-01-10"]
        );
        assert_eq!(format_rule_summary(&s.rule), "Every 3 days at 06:00");
    }

    #[test]
    fn every_2_hours_respects_active_window() {
        let s = base_schedule(
            RecurrencePattern::EveryNMinutes {
                interval_minutes: 120,
                active_start: TimeOfDay { hour: 8, minute: 0 },
                active_end: TimeOfDay {
                    hour: 20,
                    minute: 0,
                },
            },
            "2026-01-01",
            "UTC",
        );
        let occs = generate_occurrences_in_range(
            &s,
            "2026-01-01".parse().expect("valid date"),
            "2026-01-01".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        assert_eq!(occs.len(), 7); // 08, 10, 12, 14, 16, 18, 20
        assert!(occs[0].start_utc.contains("T08:00:00Z"));
        assert!(occs[6].start_utc.contains("T20:00:00Z"));
    }

    #[test]
    fn monthly_day_31_and_leap_year_clamping() {
        let s = base_schedule(
            RecurrencePattern::EveryNMonths {
                interval_months: 1,
                pattern: MonthlyPattern::DayOfMonth { day: 31 },
                at_time: TimeOfDay { hour: 9, minute: 0 },
            },
            "2024-01-31", // 2024 is leap year
            "UTC",
        );
        let occs = generate_occurrences_in_range(
            &s,
            "2024-01-01".parse().expect("valid date"),
            "2024-04-30".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        let dates: Vec<_> = occs.iter().map(|o| o.logical_date.as_str()).collect();
        assert_eq!(
            dates,
            vec!["2024-01-31", "2024-02-29", "2024-03-31", "2024-04-30"]
        );

        let non_leap = generate_occurrences_in_range(
            &s,
            "2025-02-01".parse().expect("valid date"),
            "2025-02-28".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        assert_eq!(non_leap[0].logical_date, "2025-02-28");
    }

    #[test]
    fn second_saturday_of_month() {
        let s = base_schedule(
            RecurrencePattern::EveryNMonths {
                interval_months: 1,
                pattern: MonthlyPattern::NthWeekday {
                    nth: 2,
                    weekday: Weekday::Saturday,
                },
                at_time: TimeOfDay {
                    hour: 10,
                    minute: 0,
                },
            },
            "2026-01-01",
            "UTC",
        );
        let occs = generate_occurrences_in_range(
            &s,
            "2026-01-01".parse().expect("valid date"),
            "2026-01-31".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        assert_eq!(occs.len(), 1);
        assert_eq!(occs[0].logical_date, "2026-01-10");
        assert_eq!(
            format_rule_summary(&s.rule),
            "Every month on the 2nd Saturday at 10:00"
        );
    }

    #[test]
    fn dst_spring_forward_handled_without_panic() {
        let s = base_schedule(
            RecurrencePattern::EveryNDays {
                interval_days: 1,
                at_time: TimeOfDay {
                    hour: 2,
                    minute: 30,
                },
            },
            "2026-03-07",
            "America/New_York",
        );
        // 2026-03-08 02:30 does not exist in America/New_York due to spring forward.
        let occs = generate_occurrences_in_range(
            &s,
            "2026-03-07".parse().expect("valid date"),
            "2026-03-09".parse().expect("valid date"),
            Weekday::Sunday,
            0,
            "America/New_York",
            &[],
            None,
        )
        .expect("DST gap must not panic");
        assert_eq!(occs.len(), 3);
    }

    #[test]
    fn day_start_hour_shifts_after_midnight_to_previous_logical_day() {
        let s = base_schedule(
            RecurrencePattern::SpecificTimesDaily {
                times: vec![TimeOfDay {
                    hour: 1,
                    minute: 30,
                }],
            },
            "2026-05-02",
            "UTC",
        );
        let occs = generate_occurrences_in_range(
            &s,
            "2026-05-02".parse().expect("valid date"),
            "2026-05-02".parse().expect("valid date"),
            Weekday::Monday,
            3, // logical day rolls over at 03:00
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        assert_eq!(occs[0].logical_date, "2026-05-01");
    }

    #[test]
    fn custom_cycle_3_on_1_off() {
        let s = base_schedule(
            RecurrencePattern::CustomCycle {
                phases: vec![
                    crate::models::CyclePhase {
                        label: "Workout".to_string(),
                        days: 3,
                        is_active: true,
                    },
                    crate::models::CyclePhase {
                        label: "Rest".to_string(),
                        days: 1,
                        is_active: false,
                    },
                ],
                at_time: TimeOfDay { hour: 7, minute: 0 },
            },
            "2026-01-01",
            "UTC",
        );
        let occs = generate_occurrences_in_range(
            &s,
            "2026-01-01".parse().expect("valid date"),
            "2026-01-05".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        let dates: Vec<_> = occs.iter().map(|o| o.logical_date.as_str()).collect();
        // Jan 4 is rest day
        assert_eq!(
            dates,
            vec!["2026-01-01", "2026-01-02", "2026-01-03", "2026-01-05"]
        );
    }

    #[test]
    fn rolling_after_completion_days() {
        let s = base_schedule(
            RecurrencePattern::AfterCompletionDays {
                interval_days: 3,
                at_time: TimeOfDay { hour: 6, minute: 0 },
            },
            "2026-01-01",
            "UTC",
        );
        let last_done: Date = "2026-01-02".parse().expect("valid date");
        let occs = generate_occurrences_in_range(
            &s,
            "2026-01-01".parse().expect("valid date"),
            "2026-01-10".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            Some(last_done),
        )
        .expect("should generate");
        assert_eq!(occs.len(), 1);
        assert_eq!(occs[0].logical_date, "2026-01-05");
    }

    #[test]
    fn week_start_sunday_vs_monday_every_2_weeks() {
        let s = base_schedule(
            RecurrencePattern::EveryNWeeks {
                interval_weeks: 2,
                weekdays: vec![Weekday::Sunday, Weekday::Monday],
                at_time: TimeOfDay { hour: 8, minute: 0 },
            },
            "2026-01-05", // Monday
            "UTC",
        );
        let mon_start = generate_occurrences_in_range(
            &s,
            "2026-01-05".parse().expect("valid date"),
            "2026-01-20".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        let sun_start = generate_occurrences_in_range(
            &s,
            "2026-01-05".parse().expect("valid date"),
            "2026-01-20".parse().expect("valid date"),
            Weekday::Sunday,
            0,
            "UTC",
            &[],
            None,
        )
        .expect("should generate");
        // Different week start boundaries shift which Sunday belongs to week 0 vs week 1.
        assert_ne!(
            mon_start
                .iter()
                .map(|o| &o.logical_date)
                .collect::<Vec<_>>(),
            sun_start
                .iter()
                .map(|o| &o.logical_date)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn holiday_exception_skips_date() {
        let s = base_schedule(
            RecurrencePattern::EveryNDays {
                interval_days: 1,
                at_time: TimeOfDay { hour: 8, minute: 0 },
            },
            "2026-01-01",
            "UTC",
        );
        let exceptions = vec![ScheduleException {
            id: "ex-1".to_string(),
            schedule_id: None,
            date: "2026-01-02".to_string(),
            reason: "Holiday".to_string(),
            is_vacation: true,
        }];
        let occs = generate_occurrences_in_range(
            &s,
            "2026-01-01".parse().expect("valid date"),
            "2026-01-03".parse().expect("valid date"),
            Weekday::Monday,
            0,
            "UTC",
            &exceptions,
            None,
        )
        .expect("should generate");
        let dates: Vec<_> = occs.iter().map(|o| o.logical_date.as_str()).collect();
        assert_eq!(dates, vec!["2026-01-01", "2026-01-03"]);
    }
}
