use crate::models::{
    ChecklistItem, CyclePhase, Priority, RecurrencePattern, RecurrenceRule, ReminderConfig,
    Schedule, ScheduleStatus, TargetSpec, TemplateInfo, TimeOfDay, Weekday,
};

fn make_reminder(offset_minutes: i32, repeat_interval: Option<u32>) -> ReminderConfig {
    ReminderConfig {
        id: format!("rem_{offset_minutes}"),
        offset_minutes,
        repeat_interval_minutes: repeat_interval,
        max_repeats: 2,
        enabled: true,
        full_screen_alarm: false,
        sound_enabled: true,
        vibrate_enabled: true,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_schedule(
    id: &str,
    name: &str,
    description: &str,
    category: &str,
    icon: &str,
    color_hex: &str,
    target: TargetSpec,
    pattern: RecurrencePattern,
    reminders: Vec<ReminderConfig>,
    start_date: &str,
) -> Schedule {
    Schedule {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        category: category.to_string(),
        icon: icon.to_string(),
        color_hex: color_hex.to_string(),
        target,
        rule: RecurrenceRule {
            pattern,
            timezone: String::new(),
            relative_to_last_completion: false,
            grace_period_minutes: 60,
            daily_success_threshold_pct: 80,
            window_duration_minutes: 60,
            time_mode: crate::models::TimeMode::AtTime,
        },
        reminders,
        start_date: start_date.to_string(),
        end_date: None,
        end_after_count: None,
        priority: Priority::Medium,
        status: ScheduleStatus::Active,
        chain_next_schedule_id: None,
        rule_version: 1,
        created_at_utc: String::new(),
        updated_at_utc: String::new(),
    }
}

pub fn built_in_templates(today_date: &str) -> Vec<TemplateInfo> {
    vec![
        TemplateInfo {
            id: "tpl_pomodoro_study".to_string(),
            name: "Pomodoro Study Session".to_string(),
            description: "25-minute focused study block on weekdays with timer.".to_string(),
            category: "Study".to_string(),
            icon: "school".to_string(),
            color_hex: "#4F46E5".to_string(),
            schedule: make_schedule(
                "tpl_pomodoro_study",
                "Pomodoro Study Session",
                "25-minute deep focus block. Take a 5-minute break after each session.",
                "Study",
                "school",
                "#4F46E5",
                TargetSpec::Duration { seconds: 25 * 60 },
                RecurrencePattern::EveryNWeeks {
                    interval_weeks: 1,
                    weekdays: vec![
                        Weekday::Monday,
                        Weekday::Tuesday,
                        Weekday::Wednesday,
                        Weekday::Thursday,
                        Weekday::Friday,
                    ],
                    at_time: TimeOfDay {
                        hour: 19,
                        minute: 0,
                    },
                },
                vec![make_reminder(0, Some(15))],
                today_date,
            ),
        },
        TemplateInfo {
            id: "tpl_spaced_repetition".to_string(),
            name: "Spaced Repetition Review (1-3-7-14)".to_string(),
            description: "Review flashcards on a 1, 3, 7, 14-day retention cycle.".to_string(),
            category: "Study".to_string(),
            icon: "psychology".to_string(),
            color_hex: "#7C3AED".to_string(),
            schedule: make_schedule(
                "tpl_spaced_repetition",
                "Spaced Repetition Review",
                "Recall core notes on day 1, 3, 7, and 14 for long-term memory.",
                "Study",
                "psychology",
                "#7C3AED",
                TargetSpec::Checklist {
                    items: vec![
                        ChecklistItem {
                            id: "sr_1".to_string(),
                            title: "Day 1: Initial recall".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "sr_3".to_string(),
                            title: "Day 3: Active quiz".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "sr_7".to_string(),
                            title: "Day 7: Concept synthesis".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "sr_14".to_string(),
                            title: "Day 14: Final mastery check".to_string(),
                            completed: false,
                        },
                    ],
                },
                RecurrencePattern::CustomCycle {
                    phases: vec![
                        CyclePhase {
                            label: "Review".to_string(),
                            days: 1,
                            is_active: true,
                        },
                        CyclePhase {
                            label: "Rest".to_string(),
                            days: 1,
                            is_active: false,
                        },
                        CyclePhase {
                            label: "Review".to_string(),
                            days: 1,
                            is_active: true,
                        },
                        CyclePhase {
                            label: "Rest".to_string(),
                            days: 3,
                            is_active: false,
                        },
                        CyclePhase {
                            label: "Review".to_string(),
                            days: 1,
                            is_active: true,
                        },
                        CyclePhase {
                            label: "Rest".to_string(),
                            days: 6,
                            is_active: false,
                        },
                        CyclePhase {
                            label: "Mastery".to_string(),
                            days: 1,
                            is_active: true,
                        },
                    ],
                    at_time: TimeOfDay {
                        hour: 18,
                        minute: 30,
                    },
                },
                vec![make_reminder(0, Some(30))],
                today_date,
            ),
        },
        TemplateInfo {
            id: "tpl_workout_3d".to_string(),
            name: "Workout Every 3 Days".to_string(),
            description: "Strength training with sets, reps, and rest checklist at 06:00."
                .to_string(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            schedule: make_schedule(
                "tpl_workout_3d",
                "Strength Workout",
                "Warm up 5 min, 3x12 sets with 60-90s rest, cool down stretch.",
                "Fitness",
                "fitness_center",
                "#10B981",
                TargetSpec::Checklist {
                    items: vec![
                        ChecklistItem {
                            id: "w_1".to_string(),
                            title: "Warm-up (5 min)".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "w_2".to_string(),
                            title: "Set 1 — 12 reps (60s rest)".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "w_3".to_string(),
                            title: "Set 2 — 12 reps (60s rest)".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "w_4".to_string(),
                            title: "Set 3 — 12 reps (90s rest)".to_string(),
                            completed: false,
                        },
                        ChecklistItem {
                            id: "w_5".to_string(),
                            title: "Stretch & cool down".to_string(),
                            completed: false,
                        },
                    ],
                },
                RecurrencePattern::EveryNDays {
                    interval_days: 3,
                    at_time: TimeOfDay { hour: 6, minute: 0 },
                },
                vec![make_reminder(0, Some(15))],
                today_date,
            ),
        },
        TemplateInfo {
            id: "tpl_hydration".to_string(),
            name: "Hydration (Every 2 Hours)".to_string(),
            description: "Drink water every 2 hours between 08:00 and 20:00.".to_string(),
            category: "Health".to_string(),
            icon: "water_drop".to_string(),
            color_hex: "#0EA5E9".to_string(),
            schedule: make_schedule(
                "tpl_hydration",
                "Drink Water",
                "Stay hydrated with 250 ml per reminder during active hours.",
                "Health",
                "water_drop",
                "#0EA5E9",
                TargetSpec::Number {
                    target: 250.0,
                    unit: "ml".to_string(),
                },
                RecurrencePattern::EveryNMinutes {
                    interval_minutes: 120,
                    active_start: TimeOfDay { hour: 8, minute: 0 },
                    active_end: TimeOfDay {
                        hour: 20,
                        minute: 0,
                    },
                },
                vec![make_reminder(0, None)],
                today_date,
            ),
        },
        TemplateInfo {
            id: "tpl_sleep_routine".to_string(),
            name: "Sleep Wind-Down".to_string(),
            description: "Nightly screens-off routine at 22:30 for better rest.".to_string(),
            category: "Health".to_string(),
            icon: "bedtime".to_string(),
            color_hex: "#6366F1".to_string(),
            schedule: make_schedule(
                "tpl_sleep_routine",
                "Sleep Wind-Down",
                "Dim lights, silence notifications, and prepare for 7-8 hours of sleep.",
                "Health",
                "bedtime",
                "#6366F1",
                TargetSpec::Duration { seconds: 20 * 60 },
                RecurrencePattern::EveryNDays {
                    interval_days: 1,
                    at_time: TimeOfDay {
                        hour: 22,
                        minute: 30,
                    },
                },
                vec![make_reminder(0, Some(10))],
                today_date,
            ),
        },
        TemplateInfo {
            id: "tpl_reading".to_string(),
            name: "Daily Reading".to_string(),
            description: "Read 20 pages every evening.".to_string(),
            category: "Growth".to_string(),
            icon: "menu_book".to_string(),
            color_hex: "#F59E0B".to_string(),
            schedule: make_schedule(
                "tpl_reading",
                "Read 20 Pages",
                "Focused non-fiction or fiction reading before bed.",
                "Growth",
                "menu_book",
                "#F59E0B",
                TargetSpec::Number {
                    target: 20.0,
                    unit: "pages".to_string(),
                },
                RecurrencePattern::EveryNDays {
                    interval_days: 1,
                    at_time: TimeOfDay {
                        hour: 21,
                        minute: 0,
                    },
                },
                vec![make_reminder(0, Some(30))],
                today_date,
            ),
        },
    ]
}
