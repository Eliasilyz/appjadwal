use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ScheduleStatus {
    Active,
    Paused,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Priority {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum OccurrenceStatus {
    Pending,
    Completed,
    Partial,
    Skipped,
    Missed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub fn to_jiff(self) -> jiff::civil::Weekday {
        match self {
            Weekday::Monday => jiff::civil::Weekday::Monday,
            Weekday::Tuesday => jiff::civil::Weekday::Tuesday,
            Weekday::Wednesday => jiff::civil::Weekday::Wednesday,
            Weekday::Thursday => jiff::civil::Weekday::Thursday,
            Weekday::Friday => jiff::civil::Weekday::Friday,
            Weekday::Saturday => jiff::civil::Weekday::Saturday,
            Weekday::Sunday => jiff::civil::Weekday::Sunday,
        }
    }

    pub fn from_jiff(w: jiff::civil::Weekday) -> Self {
        match w {
            jiff::civil::Weekday::Monday => Weekday::Monday,
            jiff::civil::Weekday::Tuesday => Weekday::Tuesday,
            jiff::civil::Weekday::Wednesday => Weekday::Wednesday,
            jiff::civil::Weekday::Thursday => Weekday::Thursday,
            jiff::civil::Weekday::Friday => Weekday::Friday,
            jiff::civil::Weekday::Saturday => Weekday::Saturday,
            jiff::civil::Weekday::Sunday => Weekday::Sunday,
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Weekday::Monday => "Mon",
            Weekday::Tuesday => "Tue",
            Weekday::Wednesday => "Wed",
            Weekday::Thursday => "Thu",
            Weekday::Friday => "Fri",
            Weekday::Saturday => "Sat",
            Weekday::Sunday => "Sun",
        }
    }

    pub fn full_name(self) -> &'static str {
        match self {
            Weekday::Monday => "Monday",
            Weekday::Tuesday => "Tuesday",
            Weekday::Wednesday => "Wednesday",
            Weekday::Thursday => "Thursday",
            Weekday::Friday => "Friday",
            Weekday::Saturday => "Saturday",
            Weekday::Sunday => "Sunday",
        }
    }

    pub fn to_one_based_number(self) -> u8 {
        match self {
            Weekday::Monday => 1,
            Weekday::Tuesday => 2,
            Weekday::Wednesday => 3,
            Weekday::Thursday => 4,
            Weekday::Friday => 5,
            Weekday::Saturday => 6,
            Weekday::Sunday => 7,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ChecklistItem {
    pub id: String,
    pub title: String,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Enum)]
pub enum TargetSpec {
    /// Simple yes/no completion.
    YesNo,
    /// Numeric target with a unit (e.g., 2.0 liters, 20.0 pages).
    Number { target: f64, unit: String },
    /// Duration target in seconds with built-in timer.
    Duration { seconds: u32 },
    /// Sub-task checklist.
    Checklist { items: Vec<ChecklistItem> },
    /// Maximum limit for habits to reduce (e.g., max 2 coffees/day).
    MaxLimit { limit: f64, unit: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum MonthlyPattern {
    /// Specific day of the month (1..=31). Clamped to last valid day on shorter months.
    DayOfMonth { day: u8 },
    /// Last calendar day of the month.
    LastDayOfMonth,
    /// Nth weekday of the month (e.g., nth = 2, weekday = Saturday => "2nd Saturday"; nth = -1 => last).
    NthWeekday { nth: i8, weekday: Weekday },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum QuotaPeriod {
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct TimeOfDay {
    pub hour: u8,
    pub minute: u8,
}

impl TimeOfDay {
    pub fn to_minutes(&self) -> u32 {
        u32::from(self.hour) * 60 + u32::from(self.minute)
    }

    pub fn format_hm(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct CyclePhase {
    pub label: String,
    pub days: u32,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum RecurrencePattern {
    /// 1. One-time schedule.
    Once,
    /// 2. Every N minutes within an active window (e.g., every 120 min between 08:00 and 20:00).
    EveryNMinutes {
        interval_minutes: u32,
        active_start: TimeOfDay,
        active_end: TimeOfDay,
    },
    /// 3. Every N days at a time of day.
    EveryNDays {
        interval_days: u32,
        at_time: TimeOfDay,
    },
    /// 4. Every N weeks on specific weekdays.
    EveryNWeeks {
        interval_weeks: u32,
        weekdays: Vec<Weekday>,
        at_time: TimeOfDay,
    },
    /// 5. Every N months using a day/last-day/nth-weekday pattern.
    EveryNMonths {
        interval_months: u32,
        pattern: MonthlyPattern,
        at_time: TimeOfDay,
    },
    /// 6. Yearly on a specific month & day.
    Yearly {
        month: u8,
        day: u8,
        at_time: TimeOfDay,
    },
    /// 7. X times per day/week/month on any days.
    QuotaPerPeriod {
        count: u32,
        period: QuotaPeriod,
        at_time: TimeOfDay,
    },
    /// 8. Multiple specific times per day.
    SpecificTimesDaily { times: Vec<TimeOfDay> },
    /// 9. Custom repeating cycle (e.g., 3 days workout, 1 day rest).
    CustomCycle {
        phases: Vec<CyclePhase>,
        at_time: TimeOfDay,
    },
    /// 10. Interval measured from last completion date (rolling instead of fixed calendar).
    AfterCompletionDays {
        interval_days: u32,
        at_time: TimeOfDay,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum TimeMode {
    /// Scheduled at an exact start time.
    AtTime,
    /// Deadline mode: can be completed any time from day start until the deadline time.
    ByTime,
}

fn default_time_mode_by_time() -> TimeMode {
    TimeMode::ByTime
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct RecurrenceRule {
    pub pattern: RecurrencePattern,
    /// Optional timezone ID (IANA, e.g., "Asia/Jakarta"). Falls back to system/default if empty.
    pub timezone: String,
    /// If true, uses rolling completion anchor when applicable.
    pub relative_to_last_completion: bool,
    /// Optional grace period in minutes after scheduled window end before marking missed.
    pub grace_period_minutes: u32,
    /// For hourly/multi-daily schedules: percentage (1..=100) required to count a day as successful.
    pub daily_success_threshold_pct: u8,
    /// Duration of each occurrence window in minutes (defaults to 60 if 0).
    pub window_duration_minutes: u32,
    /// Whether the scheduled time is a fixed start ("At time") or a deadline ("By time").
    /// Defaults to `ByTime` when deserializing existing schedules saved before this field existed.
    #[serde(default = "default_time_mode_by_time")]
    pub time_mode: TimeMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ReminderConfig {
    pub id: String,
    /// Offset in minutes relative to occurrence start (0 = at start, -15 = 15m before).
    pub offset_minutes: i32,
    pub repeat_interval_minutes: Option<u32>,
    pub max_repeats: u32,
    pub enabled: bool,
    pub full_screen_alarm: bool,
    pub sound_enabled: bool,
    pub vibrate_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub icon: String,
    pub color_hex: String,
    pub target: TargetSpec,
    pub rule: RecurrenceRule,
    pub reminders: Vec<ReminderConfig>,
    /// Start date in ISO format (YYYY-MM-DD).
    pub start_date: String,
    /// Optional end date in ISO format (YYYY-MM-DD).
    pub end_date: Option<String>,
    /// Optional maximum occurrence count.
    pub end_after_count: Option<u32>,
    pub priority: Priority,
    pub status: ScheduleStatus,
    /// Optional chained schedule ID to activate/surface when this schedule completes.
    pub chain_next_schedule_id: Option<String>,
    /// Optional rule version integer (incremented when rule changes; preserves past history).
    pub rule_version: u32,
    pub created_at_utc: String,
    pub updated_at_utc: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Occurrence {
    pub id: String,
    pub schedule_id: String,
    pub rule_version: u32,
    /// ISO-8601 UTC timestamp for window start.
    pub start_utc: String,
    /// ISO-8601 UTC timestamp for window end.
    pub end_utc: String,
    /// Local calendar date (YYYY-MM-DD) respecting day_start_hour.
    pub logical_date: String,
    pub status: OccurrenceStatus,
    pub recorded_value: Option<f64>,
    pub note: String,
    pub rescheduled_from_utc: Option<String>,
    pub is_skipped_reason: Option<String>,
    #[serde(default)]
    pub completed_at_utc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LogEntry {
    pub id: String,
    pub schedule_id: String,
    pub occurrence_id: Option<String>,
    /// ISO-8601 UTC timestamp when logged.
    pub timestamp_utc: String,
    /// UTC offset in seconds at the time of logging.
    pub tz_offset_seconds: i32,
    pub status: OccurrenceStatus,
    pub value: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ScheduleException {
    pub id: String,
    pub schedule_id: Option<String>, // None = global vacation/holiday
    pub date: String,                // YYYY-MM-DD
    pub reason: String,
    pub is_vacation: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct StreakPeriod {
    pub start_date: String,
    pub end_date: String,
    pub length: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct StreakInfo {
    pub schedule_id: String,
    pub current_streak: u32,
    pub best_streak: u32,
    pub freezes_available: u32,
    pub freezes_used_total: u32,
    pub last_freeze_used_date: Option<String>,
    /// Consistency score 0.0..=100.0 (exponentially weighted moving score).
    pub consistency_score: f64,
    pub total_completed: u32,
    pub total_missed: u32,
    pub total_skipped: u32,
    pub history: Vec<StreakPeriod>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TodayItem {
    pub occurrence: Occurrence,
    pub schedule_name: String,
    pub schedule_description: String,
    pub schedule_category: String,
    pub schedule_icon: String,
    pub schedule_color_hex: String,
    pub target: TargetSpec,
    pub priority: Priority,
    pub current_streak: u32,
    pub consistency_score: f64,
    pub rule_summary: String,
    pub chain_next_schedule_id: Option<String>,
    pub is_done_early: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct SchedulePreview {
    pub summary_sentence: String,
    pub next_occurrences_utc: Vec<String>,
    pub next_occurrences_local: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct ConflictWarning {
    pub schedule_a_id: String,
    pub schedule_a_name: String,
    pub schedule_b_id: String,
    pub schedule_b_name: String,
    pub overlap_start_utc: String,
    pub overlap_end_utc: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct HeatmapDay {
    pub date: String,
    pub completed: u32,
    pub missed: u32,
    pub pending: u32,
    pub total: u32,
    /// 0.0..=1.0 completion ratio.
    pub ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct HourStat {
    pub hour: u8,
    pub completed: u32,
    pub total: u32,
    pub rate_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct WeekdayStat {
    pub weekday: Weekday,
    pub completed: u32,
    pub total: u32,
    pub rate_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct StatsSummary {
    pub period_label: String,
    pub total_occurrences: u32,
    pub completed_count: u32,
    pub partial_count: u32,
    pub skipped_count: u32,
    pub missed_count: u32,
    pub completion_rate_pct: f64,
    pub previous_period_rate_pct: Option<f64>,
    pub delta_pct: Option<f64>,
    pub best_hour: Option<u8>,
    pub best_hour_samples: u32,
    pub best_weekday: Option<Weekday>,
    pub best_weekday_samples: u32,
    pub by_hour: Vec<HourStat>,
    pub by_weekday: Vec<WeekdayStat>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct UpcomingAlarm {
    pub occurrence_id: String,
    pub schedule_id: String,
    pub schedule_name: String,
    pub category: String,
    pub trigger_at_utc: String,
    pub trigger_at_epoch_ms: i64,
    pub full_screen_alarm: bool,
    pub sound_enabled: bool,
    pub vibrate_enabled: bool,
    pub reminder_id: String,
    pub is_streak_at_risk: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AppSettings {
    pub week_start: Weekday,
    /// Hour (0..=12) when a logical day rolls over (e.g., 3 means 03:00).
    pub day_start_hour: u8,
    pub quiet_hours_enabled: bool,
    pub quiet_start_hour: u8,
    pub quiet_end_hour: u8,
    pub morning_summary_enabled: bool,
    pub morning_summary_hour: u8,
    pub evening_summary_enabled: bool,
    pub evening_summary_hour: u8,
    pub streak_risk_alert_enabled: bool,
    pub theme_mode: String, // "system" | "light" | "dark"
    pub dynamic_color_enabled: bool,
    pub default_timezone: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            week_start: Weekday::Monday,
            day_start_hour: 0,
            quiet_hours_enabled: false,
            quiet_start_hour: 22,
            quiet_end_hour: 7,
            morning_summary_enabled: true,
            morning_summary_hour: 8,
            evening_summary_enabled: true,
            evening_summary_hour: 21,
            streak_risk_alert_enabled: true,
            theme_mode: "system".to_string(),
            dynamic_color_enabled: true,
            default_timezone: "UTC".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TemplateInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub icon: String,
    pub color_hex: String,
    pub schedule: Schedule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum ExerciseMetric {
    Reps,
    HoldSeconds,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WorkoutExercise {
    pub id: String,
    pub schedule_id: String,
    pub name: String,
    pub sort_order: u32,
    pub metric: ExerciseMetric,
    pub target_sets: u32,
    pub target_value: u32,
    pub rest_seconds: u32,
    pub progression_enabled: bool,
    pub progression_start: u32,
    pub progression_max: u32,
    pub progression_step: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WorkoutSetLog {
    pub id: String,
    pub occurrence_id: String,
    pub schedule_id: String,
    pub exercise_id: String,
    pub set_number: u32,
    pub actual_value: u32,
    pub target_value: u32,
    pub recorded_at_utc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WorkoutSetState {
    pub set_number: u32,
    pub target_value: u32,
    pub actual_value: Option<u32>,
    pub last_session_value: Option<u32>,
    pub last_session_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WorkoutExerciseState {
    pub exercise: WorkoutExercise,
    pub suggested_target: u32,
    pub progression_reason: String,
    pub sets: Vec<WorkoutSetState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct ActiveRestTimer {
    pub occurrence_id: String,
    pub exercise_id: String,
    pub exercise_name: String,
    pub set_number: u32,
    pub duration_seconds: u32,
    pub end_epoch_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct WorkoutSessionState {
    pub occurrence_id: String,
    pub schedule_id: String,
    pub exercises: Vec<WorkoutExerciseState>,
    pub total_sets: u32,
    pub recorded_sets: u32,
    pub is_complete: bool,
    pub active_rest: Option<ActiveRestTimer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct RecordWorkoutSetResult {
    pub session: WorkoutSessionState,
    pub session_just_completed: bool,
    pub streak: Option<StreakInfo>,
    pub rest_timer: Option<ActiveRestTimer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct BackupPreview {
    pub schema_version: u32,
    pub exported_at_utc: String,
    pub schedule_count: u32,
    pub occurrence_count: u32,
    pub log_count: u32,
    pub workout_exercise_count: u32,
    pub workout_set_log_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct BackupBundle {
    pub schema_version: u32,
    pub exported_at_utc: String,
    pub settings: AppSettings,
    pub schedules: Vec<Schedule>,
    pub occurrences: Vec<Occurrence>,
    pub logs: Vec<LogEntry>,
    pub exceptions: Vec<ScheduleException>,
    #[serde(default)]
    pub workout_exercises: Vec<WorkoutExercise>,
    #[serde(default)]
    pub workout_set_logs: Vec<WorkoutSetLog>,
}
