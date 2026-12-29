pub mod db;
pub mod error;
pub mod export;
pub mod models;
pub mod schedule_engine;
pub mod stats_engine;
pub mod streak_engine;
pub mod templates;
pub mod workout_engine;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use jiff::Span;
use uuid::Uuid;

use crate::db::{Database, CURRENT_SCHEMA_VERSION};
use crate::error::{CoreError, CoreResult};
use crate::models::{
    ActiveRestTimer, AppSettings, BackupBundle, BackupPreview, ConflictWarning, HeatmapDay,
    LogEntry, Occurrence, OccurrenceStatus, RecordWorkoutSetResult, Schedule, ScheduleException,
    SchedulePreview, ScheduleStatus, StatsSummary, StreakInfo, TemplateInfo, TodayItem,
    UpcomingAlarm, WorkoutExercise, WorkoutSessionState, WorkoutSetLog,
};
use crate::schedule_engine::{
    detect_conflicts, format_rule_summary, generate_occurrences_in_range, parse_date,
    parse_timestamp, preview_schedule, resolve_timezone, validate_rule,
};

uniffi::setup_scaffolding!();

/// Simple version check exported for Phase 0 bridge smoke tests.
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Returns a deterministic English greeting confirming the Rust core bridge is active.
#[uniffi::export]
pub fn health_check() -> String {
    format!("Cadence core v{} ready (offline-first)", core_version())
}

/// Pure helper computing remaining seconds from an absolute end timestamp.
#[uniffi::export]
pub fn compute_rest_remaining_seconds(end_epoch_ms: i64, now_epoch_ms: i64) -> u32 {
    workout_engine::compute_rest_remaining_seconds(end_epoch_ms, now_epoch_ms)
}

/// Preview any schedule rule without saving it to the database.
#[uniffi::export]
pub fn preview_schedule_rule(
    schedule: Schedule,
    from_utc: String,
    count: u32,
    fallback_tz: String,
) -> CoreResult<SchedulePreview> {
    let settings = AppSettings::default();
    preview_schedule(
        &schedule,
        &from_utc,
        count.clamp(1, 20) as usize,
        settings.week_start,
        settings.day_start_hour,
        &fallback_tz,
    )
}

#[derive(uniffi::Object)]
pub struct CadenceCore {
    db: Mutex<Database>,
}

#[uniffi::export]
impl CadenceCore {
    #[uniffi::constructor]
    pub fn open(db_path: String) -> CoreResult<Arc<Self>> {
        let db = Database::open_file(&db_path)?;
        Ok(Arc::new(Self { db: Mutex::new(db) }))
    }

    #[uniffi::constructor]
    pub fn open_in_memory() -> CoreResult<Arc<Self>> {
        let db = Database::open_in_memory()?;
        Ok(Arc::new(Self { db: Mutex::new(db) }))
    }

    pub fn get_settings(&self) -> CoreResult<AppSettings> {
        let db = self.db.lock()?;
        db.get_settings()
    }

    pub fn save_settings(&self, settings: AppSettings) -> CoreResult<()> {
        if settings.day_start_hour > 12 {
            return Err(CoreError::InvalidInput {
                detail: "Day start hour must be between 0 and 12.".to_string(),
            });
        }
        let db = self.db.lock()?;
        db.save_settings(&settings)
    }

    pub fn list_templates(&self, today_date: String) -> Vec<TemplateInfo> {
        templates::built_in_templates(&today_date)
    }

    pub fn create_schedule(&self, mut schedule: Schedule, now_utc: String) -> CoreResult<Schedule> {
        if schedule.name.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: "Schedule name cannot be empty.".to_string(),
            });
        }
        validate_rule(&schedule.rule)?;
        let _ = parse_date(&schedule.start_date)?;

        if schedule.id.trim().is_empty() {
            schedule.id = Uuid::new_v4().to_string();
        }
        schedule.rule_version = 1;
        schedule.created_at_utc = now_utc.clone();
        schedule.updated_at_utc = now_utc.clone();

        let db = self.db.lock()?;
        db.upsert_schedule(&schedule)?;
        self.materialize_for_schedule_locked(&db, &schedule, &now_utc, 30)?;
        Ok(schedule)
    }

    /// Updating a schedule increments `rule_version` if its rule changed and only
    /// regenerates future *pending* occurrences, preserving all past history.
    pub fn update_schedule(&self, mut schedule: Schedule, now_utc: String) -> CoreResult<Schedule> {
        if schedule.name.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: "Schedule name cannot be empty.".to_string(),
            });
        }
        validate_rule(&schedule.rule)?;
        let _ = parse_date(&schedule.start_date)?;

        let db = self.db.lock()?;
        let existing = db
            .get_schedule(&schedule.id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Schedule '{}' not found.", schedule.id),
            })?;

        let rule_changed =
            existing.rule != schedule.rule || existing.start_date != schedule.start_date;
        schedule.rule_version = if rule_changed {
            existing.rule_version.saturating_add(1)
        } else {
            existing.rule_version
        };
        schedule.created_at_utc = existing.created_at_utc;
        schedule.updated_at_utc = now_utc.clone();

        db.upsert_schedule(&schedule)?;
        if rule_changed {
            db.delete_all_pending_occurrences(&schedule.id)?;
        }
        if schedule.status == ScheduleStatus::Active {
            self.materialize_for_schedule_locked(&db, &schedule, &now_utc, 30)?;
        }
        Ok(schedule)
    }

    pub fn set_schedule_status(
        &self,
        schedule_id: String,
        status: ScheduleStatus,
        now_utc: String,
    ) -> CoreResult<Schedule> {
        let db = self.db.lock()?;
        let mut s = db
            .get_schedule(&schedule_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Schedule '{schedule_id}' not found."),
            })?;
        s.status = status;
        s.updated_at_utc = now_utc.clone();
        db.upsert_schedule(&s)?;
        if status == ScheduleStatus::Active {
            self.materialize_for_schedule_locked(&db, &s, &now_utc, 30)?;
        }
        Ok(s)
    }

    pub fn delete_schedule(&self, schedule_id: String) -> CoreResult<()> {
        let db = self.db.lock()?;
        db.delete_schedule(&schedule_id)
    }

    pub fn get_schedule(&self, schedule_id: String) -> CoreResult<Option<Schedule>> {
        let db = self.db.lock()?;
        db.get_schedule(&schedule_id)
    }

    pub fn list_schedules(&self, include_archived: bool) -> CoreResult<Vec<Schedule>> {
        let db = self.db.lock()?;
        db.list_schedules(include_archived)
    }

    /// Ensure occurrences exist across [now - 7 days, now + horizon_days] for all active schedules,
    /// and mark overdue occurrences past their grace period as Missed.
    pub fn sync_occurrences(&self, now_utc: String, horizon_days: u32) -> CoreResult<()> {
        let db = self.db.lock()?;
        let schedules = db.list_schedules(false)?;
        for s in schedules {
            if s.status == ScheduleStatus::Active {
                self.materialize_for_schedule_locked(&db, &s, &now_utc, horizon_days.max(7))?;
            }
        }
        self.mark_missed_locked(&db, &now_utc)?;
        Ok(())
    }

    pub fn get_today_items(
        &self,
        logical_date: String,
        now_utc: String,
    ) -> CoreResult<Vec<TodayItem>> {
        let db = self.db.lock()?;
        let schedules = db.list_schedules(true)?;
        let sched_map: HashMap<String, Schedule> =
            schedules.into_iter().map(|s| (s.id.clone(), s)).collect();

        // Ensure today's occurrences exist for active schedules
        for s in sched_map.values() {
            if s.status == ScheduleStatus::Active {
                self.materialize_for_schedule_locked(&db, s, &now_utc, 14)?;
            }
        }

        let occs = db.list_occurrences_for_date(&logical_date)?;
        let mut items = Vec::new();
        for occ in occs {
            if let Some(s) = sched_map.get(&occ.schedule_id) {
                if s.status == ScheduleStatus::Archived {
                    continue;
                }
                let all_for_s = db.list_occurrences_for_schedule(&s.id)?;
                let streak = streak_engine::compute_streak(s, &all_for_s);
                let is_done_early = s.rule.time_mode == crate::models::TimeMode::AtTime
                    && occ.status == OccurrenceStatus::Completed
                    && match (&occ.completed_at_utc, parse_timestamp(&occ.start_utc)) {
                        (Some(done_str), Ok(start_ts)) => parse_timestamp(done_str)
                            .map(|done_ts| done_ts < start_ts)
                            .unwrap_or(false),
                        _ => false,
                    };
                items.push(TodayItem {
                    occurrence: occ,
                    schedule_name: s.name.clone(),
                    schedule_description: s.description.clone(),
                    schedule_category: s.category.clone(),
                    schedule_icon: s.icon.clone(),
                    schedule_color_hex: s.color_hex.clone(),
                    target: s.target.clone(),
                    priority: s.priority,
                    current_streak: streak.current_streak,
                    consistency_score: streak.consistency_score,
                    rule_summary: format_rule_summary(&s.rule),
                    chain_next_schedule_id: s.chain_next_schedule_id.clone(),
                    is_done_early,
                });
            }
        }
        Ok(items)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_occurrence(
        &self,
        occurrence_id: String,
        status: OccurrenceStatus,
        value: Option<f64>,
        note: String,
        timestamp_utc: String,
        tz_offset_seconds: i32,
        skip_reason: Option<String>,
    ) -> CoreResult<StreakInfo> {
        let now_ts = parse_timestamp(&timestamp_utc)?;
        let db = self.db.lock()?;
        let mut occ = db
            .get_occurrence(&occurrence_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Occurrence '{occurrence_id}' not found."),
            })?;

        // Enforce 7-day backfill limit when marking past occurrences.
        let occ_ts = parse_timestamp(&occ.start_utc)?;
        let age_seconds = now_ts.as_second() - occ_ts.as_second();
        if age_seconds > 7 * 24 * 60 * 60 + 24 * 60 * 60 {
            return Err(CoreError::InvalidInput {
                detail: "Backfill is limited to 7 days in the past.".to_string(),
            });
        }

        occ.status = status;
        occ.recorded_value = value;
        occ.note = note.clone();
        occ.is_skipped_reason = skip_reason;
        occ.completed_at_utc = match status {
            OccurrenceStatus::Completed | OccurrenceStatus::Partial => Some(timestamp_utc.clone()),
            OccurrenceStatus::Pending | OccurrenceStatus::Skipped | OccurrenceStatus::Missed => {
                None
            }
        };
        db.upsert_occurrence(&occ)?;

        let log = LogEntry {
            id: Uuid::new_v4().to_string(),
            schedule_id: occ.schedule_id.clone(),
            occurrence_id: Some(occ.id.clone()),
            timestamp_utc,
            tz_offset_seconds,
            status,
            value,
            note,
        };
        db.insert_log(&log)?;

        let schedule = db
            .get_schedule(&occ.schedule_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Schedule '{}' not found.", occ.schedule_id),
            })?;
        let all_occs = db.list_occurrences_for_schedule(&schedule.id)?;
        Ok(streak_engine::compute_streak(&schedule, &all_occs))
    }

    pub fn reschedule_occurrence(
        &self,
        occurrence_id: String,
        new_start_utc: String,
        new_end_utc: String,
    ) -> CoreResult<Occurrence> {
        let _ = parse_timestamp(&new_start_utc)?;
        let _ = parse_timestamp(&new_end_utc)?;
        let db = self.db.lock()?;
        let settings = db.get_settings()?;
        let mut occ = db
            .get_occurrence(&occurrence_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Occurrence '{occurrence_id}' not found."),
            })?;
        let schedule = db
            .get_schedule(&occ.schedule_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Schedule '{}' not found.", occ.schedule_id),
            })?;

        let tz = resolve_timezone(&schedule.rule.timezone, &settings.default_timezone);
        let new_zoned = parse_timestamp(&new_start_utc)?.to_zoned(tz);
        if occ.rescheduled_from_utc.is_none() {
            occ.rescheduled_from_utc = Some(occ.start_utc.clone());
        }
        occ.start_utc = new_start_utc;
        occ.end_utc = new_end_utc;
        occ.logical_date =
            schedule_engine::to_logical_date(&new_zoned, settings.day_start_hour).to_string();
        occ.status = OccurrenceStatus::Pending;
        db.upsert_occurrence(&occ)?;
        Ok(occ)
    }

    pub fn get_streak(&self, schedule_id: String) -> CoreResult<StreakInfo> {
        let db = self.db.lock()?;
        let s = db
            .get_schedule(&schedule_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Schedule '{schedule_id}' not found."),
            })?;
        let occs = db.list_occurrences_for_schedule(&schedule_id)?;
        Ok(streak_engine::compute_streak(&s, &occs))
    }

    pub fn get_heatmap(&self, start_date: String, end_date: String) -> CoreResult<Vec<HeatmapDay>> {
        let db = self.db.lock()?;
        let occs = db.list_occurrences_in_date_range(&start_date, &end_date)?;
        Ok(stats_engine::compute_heatmap(&occs, &start_date, &end_date))
    }

    pub fn get_stats(
        &self,
        period_label: String,
        start_date: String,
        end_date: String,
        prev_start_date: String,
        prev_end_date: String,
        fallback_tz: String,
    ) -> CoreResult<StatsSummary> {
        let db = self.db.lock()?;
        let settings = db.get_settings()?;
        let tz = if !settings.default_timezone.trim().is_empty()
            && settings.default_timezone.trim() != "UTC"
        {
            settings.default_timezone.clone()
        } else if !fallback_tz.trim().is_empty() {
            fallback_tz
        } else {
            "UTC".to_string()
        };
        let cur = db.list_occurrences_in_date_range(&start_date, &end_date)?;
        let prev = db.list_occurrences_in_date_range(&prev_start_date, &prev_end_date)?;
        Ok(stats_engine::compute_stats_summary(
            &period_label,
            &cur,
            &prev,
            &tz,
        ))
    }

    pub fn detect_conflicts_for_date(
        &self,
        logical_date: String,
    ) -> CoreResult<Vec<ConflictWarning>> {
        let db = self.db.lock()?;
        let occs = db.list_occurrences_for_date(&logical_date)?;
        let names: HashMap<String, String> = db
            .list_schedules(false)?
            .into_iter()
            .map(|s| (s.id, s.name))
            .collect();
        Ok(detect_conflicts(&occs, &names))
    }

    /// Return only the nearest upcoming alarms (capped) so Android never exceeds AlarmManager limits.
    pub fn get_upcoming_alarms(
        &self,
        now_utc: String,
        max_count: u32,
    ) -> CoreResult<Vec<UpcomingAlarm>> {
        let now_ts = parse_timestamp(&now_utc)?;
        let now_ms = now_ts.as_millisecond();
        let db = self.db.lock()?;
        let settings = db.get_settings()?;
        let schedules = db.list_schedules(false)?;

        let mut alarms = Vec::new();
        for s in schedules {
            if s.status != ScheduleStatus::Active {
                continue;
            }
            self.materialize_for_schedule_locked(&db, &s, &now_utc, 7)?;
            let occs = db.list_occurrences_for_schedule(&s.id)?;
            let streak = streak_engine::compute_streak(&s, &occs);
            let tz = resolve_timezone(&s.rule.timezone, &settings.default_timezone);

            for occ in occs {
                if occ.status != OccurrenceStatus::Pending {
                    continue;
                }
                let anchor_str = if s.rule.time_mode == crate::models::TimeMode::ByTime {
                    &occ.end_utc
                } else {
                    &occ.start_utc
                };
                let occ_ts = match parse_timestamp(anchor_str) {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                for rem in &s.reminders {
                    if !rem.enabled {
                        continue;
                    }
                    let trigger_ts = occ_ts
                        .checked_add(Span::new().minutes(i64::from(rem.offset_minutes)))
                        .unwrap_or(occ_ts);
                    let trigger_ms = trigger_ts.as_millisecond();
                    if trigger_ms <= now_ms {
                        continue;
                    }
                    if settings.quiet_hours_enabled {
                        let local_hour = trigger_ts.to_zoned(tz.clone()).hour();
                        let h = u8::try_from(local_hour.max(0)).unwrap_or(0);
                        if is_in_quiet_hours(h, settings.quiet_start_hour, settings.quiet_end_hour)
                        {
                            continue;
                        }
                    }
                    alarms.push(UpcomingAlarm {
                        occurrence_id: occ.id.clone(),
                        schedule_id: s.id.clone(),
                        schedule_name: s.name.clone(),
                        category: s.category.clone(),
                        trigger_at_utc: trigger_ts.to_string(),
                        trigger_at_epoch_ms: trigger_ms,
                        full_screen_alarm: rem.full_screen_alarm,
                        sound_enabled: rem.sound_enabled,
                        vibrate_enabled: rem.vibrate_enabled,
                        reminder_id: rem.id.clone(),
                        is_streak_at_risk: streak.current_streak >= 3,
                    });
                }
            }
        }

        alarms.sort_by_key(|a| a.trigger_at_epoch_ms);
        alarms.truncate(max_count.clamp(1, 50) as usize);
        Ok(alarms)
    }

    pub fn add_exception(&self, mut exception: ScheduleException) -> CoreResult<ScheduleException> {
        let _ = parse_date(&exception.date)?;
        if exception.id.trim().is_empty() {
            exception.id = Uuid::new_v4().to_string();
        }
        let db = self.db.lock()?;
        db.upsert_exception(&exception)?;
        Ok(exception)
    }

    pub fn remove_exception(&self, id: String) -> CoreResult<()> {
        let db = self.db.lock()?;
        db.delete_exception(&id)
    }

    pub fn list_exceptions(&self) -> CoreResult<Vec<ScheduleException>> {
        let db = self.db.lock()?;
        db.list_exceptions()
    }

    pub fn export_backup_json(&self, exported_at_utc: String) -> CoreResult<String> {
        let db = self.db.lock()?;
        let bundle = BackupBundle {
            schema_version: CURRENT_SCHEMA_VERSION,
            exported_at_utc,
            settings: db.get_settings()?,
            schedules: db.list_schedules(true)?,
            occurrences: db.list_all_occurrences()?,
            logs: db.list_all_logs()?,
            exceptions: db.list_exceptions()?,
            workout_exercises: db.list_all_workout_exercises()?,
            workout_set_logs: db.list_all_workout_set_logs()?,
        };
        export::bundle_to_json(&bundle)
    }

    pub fn validate_backup_json(&self, json: String) -> CoreResult<BackupPreview> {
        let bundle = export::json_to_bundle(&json)?;
        export::validate_backup_bundle(&bundle, CURRENT_SCHEMA_VERSION)
    }

    pub fn import_backup_json(&self, json: String) -> CoreResult<()> {
        let bundle = export::json_to_bundle(&json)?;
        let _ = export::validate_backup_bundle(&bundle, CURRENT_SCHEMA_VERSION)?;
        let db = self.db.lock()?;
        db.replace_all_from_backup(
            &bundle.settings,
            &bundle.schedules,
            &bundle.occurrences,
            &bundle.logs,
            &bundle.exceptions,
            &bundle.workout_exercises,
            &bundle.workout_set_logs,
        )
    }

    pub fn save_workout_exercise(
        &self,
        mut exercise: WorkoutExercise,
    ) -> CoreResult<WorkoutExercise> {
        if exercise.name.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: "Exercise name cannot be empty.".to_string(),
            });
        }
        if exercise.target_sets == 0 {
            return Err(CoreError::InvalidInput {
                detail: "Target sets must be at least 1.".to_string(),
            });
        }
        if exercise.target_value == 0 {
            exercise.target_value = exercise.progression_start.max(1);
        }
        if exercise.rest_seconds == 0 {
            exercise.rest_seconds = 60;
        }
        if exercise.progression_step == 0 {
            exercise.progression_step = 1;
        }
        if exercise.id.trim().is_empty() {
            exercise.id = Uuid::new_v4().to_string();
        }
        exercise.name = exercise.name.trim().to_string();
        let db = self.db.lock()?;
        let _ = db
            .get_schedule(&exercise.schedule_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Schedule '{}' not found.", exercise.schedule_id),
            })?;
        db.upsert_workout_exercise(&exercise)?;
        Ok(exercise)
    }

    pub fn list_workout_exercises(&self, schedule_id: String) -> CoreResult<Vec<WorkoutExercise>> {
        let db = self.db.lock()?;
        db.list_workout_exercises_for_schedule(&schedule_id)
    }

    pub fn delete_workout_exercise(&self, exercise_id: String) -> CoreResult<()> {
        let db = self.db.lock()?;
        db.delete_workout_exercise(&exercise_id)
    }

    pub fn get_workout_session(
        &self,
        occurrence_id: String,
        now_epoch_ms: i64,
    ) -> CoreResult<WorkoutSessionState> {
        let db = self.db.lock()?;
        let occ = db
            .get_occurrence(&occurrence_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Occurrence '{occurrence_id}' not found."),
            })?;
        self.build_workout_session_locked(&db, &occ.id, &occ.schedule_id, now_epoch_ms)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_workout_set(
        &self,
        occurrence_id: String,
        exercise_id: String,
        set_number: u32,
        actual_value: u32,
        target_value: u32,
        timestamp_utc: String,
        tz_offset_seconds: i32,
        now_epoch_ms: i64,
    ) -> CoreResult<RecordWorkoutSetResult> {
        if set_number == 0 {
            return Err(CoreError::InvalidInput {
                detail: "Set number must be at least 1.".to_string(),
            });
        }
        let _ = parse_timestamp(&timestamp_utc)?;

        let db = self.db.lock()?;
        let mut occ = db
            .get_occurrence(&occurrence_id)?
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Occurrence '{occurrence_id}' not found."),
            })?;
        let exercises = db.list_workout_exercises_for_schedule(&occ.schedule_id)?;
        let exercise = exercises
            .iter()
            .find(|e| e.id == exercise_id)
            .cloned()
            .ok_or_else(|| CoreError::NotFound {
                detail: format!("Exercise '{exercise_id}' not found."),
            })?;

        let log = WorkoutSetLog {
            id: Uuid::new_v4().to_string(),
            occurrence_id: occ.id.clone(),
            schedule_id: occ.schedule_id.clone(),
            exercise_id: exercise.id.clone(),
            set_number,
            actual_value,
            target_value: target_value.max(1),
            recorded_at_utc: timestamp_utc.clone(),
        };
        db.upsert_workout_set_log(&log)?;

        let session_before_timer =
            self.build_workout_session_locked(&db, &occ.id, &occ.schedule_id, now_epoch_ms)?;
        let mut session_just_completed = false;
        let mut streak = None;
        let mut rest_timer = None;

        if session_before_timer.is_complete {
            // Last set completed: clear any running rest timer and mark schedule occurrence complete.
            db.clear_active_rest_timer()?;
            if occ.status != OccurrenceStatus::Completed {
                occ.status = OccurrenceStatus::Completed;
                occ.completed_at_utc = Some(timestamp_utc.clone());
                if occ.note.trim().is_empty() {
                    occ.note = "Workout session completed".to_string();
                }
                db.upsert_occurrence(&occ)?;

                let entry = LogEntry {
                    id: Uuid::new_v4().to_string(),
                    schedule_id: occ.schedule_id.clone(),
                    occurrence_id: Some(occ.id.clone()),
                    timestamp_utc,
                    tz_offset_seconds,
                    status: OccurrenceStatus::Completed,
                    value: Some(f64::from(session_before_timer.recorded_sets)),
                    note: "Workout session completed".to_string(),
                };
                db.insert_log(&entry)?;
                session_just_completed = true;
            }
            let schedule =
                db.get_schedule(&occ.schedule_id)?
                    .ok_or_else(|| CoreError::NotFound {
                        detail: format!("Schedule '{}' not found.", occ.schedule_id),
                    })?;
            let all_occs = db.list_occurrences_for_schedule(&schedule.id)?;
            streak = Some(streak_engine::compute_streak(&schedule, &all_occs));
        } else if exercise.rest_seconds > 0 {
            let end_ms = now_epoch_ms.saturating_add(i64::from(exercise.rest_seconds) * 1000);
            let timer = ActiveRestTimer {
                occurrence_id: occ.id.clone(),
                exercise_id: exercise.id.clone(),
                exercise_name: exercise.name.clone(),
                set_number,
                duration_seconds: exercise.rest_seconds,
                end_epoch_ms: end_ms,
            };
            db.save_active_rest_timer(&timer)?;
            rest_timer = Some(timer);
        }

        let session =
            self.build_workout_session_locked(&db, &occ.id, &occ.schedule_id, now_epoch_ms)?;
        Ok(RecordWorkoutSetResult {
            session,
            session_just_completed,
            streak,
            rest_timer,
        })
    }

    pub fn get_active_rest_timer(&self, now_epoch_ms: i64) -> CoreResult<Option<ActiveRestTimer>> {
        let db = self.db.lock()?;
        self.load_live_rest_timer_locked(&db, now_epoch_ms)
    }

    pub fn adjust_rest_timer(
        &self,
        delta_seconds: i32,
        now_epoch_ms: i64,
    ) -> CoreResult<Option<ActiveRestTimer>> {
        let db = self.db.lock()?;
        let Some(mut timer) = db.get_active_rest_timer()? else {
            return Ok(None);
        };
        let new_end = timer
            .end_epoch_ms
            .saturating_add(i64::from(delta_seconds) * 1000);
        if new_end <= now_epoch_ms {
            db.clear_active_rest_timer()?;
            return Ok(None);
        }
        timer.end_epoch_ms = new_end;
        db.save_active_rest_timer(&timer)?;
        Ok(Some(timer))
    }

    pub fn skip_rest_timer(&self) -> CoreResult<()> {
        let db = self.db.lock()?;
        db.clear_active_rest_timer()
    }

    pub fn export_csv(&self) -> CoreResult<String> {
        let db = self.db.lock()?;
        let schedules = db.list_schedules(true)?;
        let occurrences = db.list_all_occurrences()?;
        let logs = db.list_all_logs()?;
        Ok(export::logs_to_csv(&schedules, &occurrences, &logs))
    }
}

impl CadenceCore {
    fn materialize_for_schedule_locked(
        &self,
        db: &Database,
        schedule: &Schedule,
        now_utc: &str,
        horizon_days: u32,
    ) -> CoreResult<()> {
        let settings = db.get_settings()?;
        let tz = resolve_timezone(&schedule.rule.timezone, &settings.default_timezone);
        let now_zoned = parse_timestamp(now_utc)?.to_zoned(tz);
        let today = now_zoned.date();
        let range_start = today.checked_sub(Span::new().days(7)).unwrap_or(today);
        let range_end = today
            .checked_add(Span::new().days(i64::from(horizon_days)))
            .unwrap_or(today);
        let exceptions = db.list_exceptions()?;
        let last_completed = db
            .last_completed_date_for_schedule(&schedule.id)?
            .and_then(|s| parse_date(&s).ok());

        let generated = generate_occurrences_in_range(
            schedule,
            range_start,
            range_end,
            settings.week_start,
            settings.day_start_hour,
            &settings.default_timezone,
            &exceptions,
            last_completed,
        )?;
        for occ in generated {
            db.insert_occurrence_ignore(&occ)?;
        }
        Ok(())
    }

    fn mark_missed_locked(&self, db: &Database, now_utc: &str) -> CoreResult<()> {
        let now_ts = parse_timestamp(now_utc)?;
        let schedules: HashMap<String, Schedule> = db
            .list_schedules(true)?
            .into_iter()
            .map(|s| (s.id.clone(), s))
            .collect();
        let all_occs = db.list_all_occurrences()?;
        for mut occ in all_occs {
            if occ.status != OccurrenceStatus::Pending {
                continue;
            }
            let Some(s) = schedules.get(&occ.schedule_id) else {
                continue;
            };
            let end_ts = match parse_timestamp(&occ.end_utc) {
                Ok(t) => t,
                Err(_) => continue,
            };
            let deadline = end_ts
                .checked_add(Span::new().minutes(i64::from(s.rule.grace_period_minutes)))
                .unwrap_or(end_ts);
            if now_ts > deadline {
                occ.status = OccurrenceStatus::Missed;
                db.upsert_occurrence(&occ)?;
            }
        }
        Ok(())
    }

    fn load_live_rest_timer_locked(
        &self,
        db: &Database,
        now_epoch_ms: i64,
    ) -> CoreResult<Option<ActiveRestTimer>> {
        let Some(timer) = db.get_active_rest_timer()? else {
            return Ok(None);
        };
        if timer.end_epoch_ms <= now_epoch_ms {
            db.clear_active_rest_timer()?;
            return Ok(None);
        }
        Ok(Some(timer))
    }

    fn build_workout_session_locked(
        &self,
        db: &Database,
        occurrence_id: &str,
        schedule_id: &str,
        now_epoch_ms: i64,
    ) -> CoreResult<WorkoutSessionState> {
        let exercises = db.list_workout_exercises_for_schedule(schedule_id)?;
        let current_logs = db.list_workout_set_logs_for_occurrence(occurrence_id)?;
        let mut last_logs_by_exercise = HashMap::new();
        for ex in &exercises {
            let last = db.list_last_session_logs_for_exercise(&ex.id, occurrence_id)?;
            last_logs_by_exercise.insert(ex.id.clone(), last);
        }
        let active_rest = self.load_live_rest_timer_locked(db, now_epoch_ms)?;
        Ok(workout_engine::build_session_state(
            occurrence_id,
            schedule_id,
            &exercises,
            &current_logs,
            &last_logs_by_exercise,
            active_rest,
        ))
    }
}

fn is_in_quiet_hours(hour: u8, start_hour: u8, end_hour: u8) -> bool {
    if start_hour == end_hour {
        return false;
    }
    if start_hour < end_hour {
        hour >= start_hour && hour < end_hour
    } else {
        hour >= start_hour || hour < end_hour
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        Priority, RecurrencePattern, RecurrenceRule, ReminderConfig, TargetSpec, TimeOfDay,
    };

    #[test]
    fn full_core_lifecycle_workout_every_3_days_and_rule_edit_preserves_history() {
        let core = CadenceCore::open_in_memory().expect("in-memory db");
        let workout = Schedule {
            id: "workout-1".to_string(),
            name: "Workout".to_string(),
            description: "Strength session".to_string(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 3,
                    at_time: TimeOfDay { hour: 6, minute: 0 },
                },
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 180,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::AtTime,
            },
            reminders: vec![ReminderConfig {
                id: "r1".to_string(),
                offset_minutes: 0,
                repeat_interval_minutes: Some(15),
                max_repeats: 2,
                enabled: true,
                full_screen_alarm: false,
                sound_enabled: true,
                vibrate_enabled: true,
            }],
            start_date: "2026-01-01".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };

        let saved = core
            .create_schedule(workout, "2026-01-01T00:00:00Z".to_string())
            .expect("create schedule");
        assert_eq!(saved.rule_version, 1);

        let day1 = core
            .get_today_items("2026-01-01".to_string(), "2026-01-01T05:00:00Z".to_string())
            .expect("day1 items");
        assert_eq!(day1.len(), 1);

        // No workout on Jan 2
        let day2 = core
            .get_today_items("2026-01-02".to_string(), "2026-01-02T05:00:00Z".to_string())
            .expect("day2 items");
        assert!(day2.is_empty());

        let streak = core
            .record_occurrence(
                day1[0].occurrence.id.clone(),
                OccurrenceStatus::Completed,
                None,
                "Felt strong".to_string(),
                "2026-01-01T06:20:00Z".to_string(),
                0,
                None,
            )
            .expect("complete day1");
        assert_eq!(streak.current_streak, 1);

        // Editing rule bumps rule_version and preserves completed Jan 1 occurrence.
        let mut updated = saved.clone();
        updated.rule.pattern = RecurrencePattern::EveryNDays {
            interval_days: 2,
            at_time: TimeOfDay { hour: 7, minute: 0 },
        };
        let saved2 = core
            .update_schedule(updated, "2026-01-02T00:00:00Z".to_string())
            .expect("update schedule");
        assert_eq!(saved2.rule_version, 2);

        let streak_after = core
            .get_streak("workout-1".to_string())
            .expect("streak after edit");
        assert_eq!(streak_after.total_completed, 1);

        // Backup & restore round-trip
        let json = core
            .export_backup_json("2026-01-02T00:00:00Z".to_string())
            .expect("export json");
        let core2 = CadenceCore::open_in_memory().expect("second db");
        core2.import_backup_json(json).expect("import json");
        assert_eq!(core2.list_schedules(true).expect("list").len(), 1);
    }

    #[test]
    fn changing_start_date_to_yesterday_clears_todays_pending_for_rest_day() {
        let core = CadenceCore::open_in_memory().expect("db");
        let workout = Schedule {
            id: "wo-rest".to_string(),
            name: "Home Workout".to_string(),
            description: "Push-ups 3x12\nSquats 3x15\nPlank 60s".to_string(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 2,
                    at_time: TimeOfDay { hour: 6, minute: 0 },
                },
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 60,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::AtTime,
            },
            reminders: Vec::new(),
            start_date: "2026-01-02".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };

        let created = core
            .create_schedule(workout, "2026-01-02T12:00:00Z".to_string())
            .expect("create");
        let today_before = core
            .get_today_items("2026-01-02".to_string(), "2026-01-02T12:00:00Z".to_string())
            .expect("before");
        assert_eq!(today_before.len(), 1);
        assert!(today_before[0].schedule_description.contains("Push-ups"));

        // Move start date to yesterday (2026-01-01) so today (2026-01-02) is a rest day.
        let mut updated = created;
        updated.start_date = "2026-01-01".to_string();
        core.update_schedule(updated, "2026-01-02T12:05:00Z".to_string())
            .expect("update start_date");

        let today_after = core
            .get_today_items("2026-01-02".to_string(), "2026-01-02T12:05:00Z".to_string())
            .expect("after");
        assert!(today_after.is_empty());

        let tomorrow = core
            .get_today_items("2026-01-03".to_string(), "2026-01-02T12:05:00Z".to_string())
            .expect("tomorrow");
        assert_eq!(tomorrow.len(), 1);
    }

    #[test]
    fn completing_before_start_time_sets_is_done_early() {
        let core = CadenceCore::open_in_memory().expect("db");
        let night_habit = Schedule {
            id: "night-1".to_string(),
            name: "Night Reading".to_string(),
            description: String::new(),
            category: "Growth".to_string(),
            icon: "menu_book".to_string(),
            color_hex: "#4F46E5".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 1,
                    at_time: TimeOfDay {
                        hour: 23,
                        minute: 0,
                    },
                },
                timezone: "Asia/Jakarta".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 60,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::AtTime,
            },
            reminders: Vec::new(),
            start_date: "2026-12-28".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::Medium,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        core.create_schedule(night_habit, "2026-12-28T02:00:00Z".to_string())
            .expect("create");
        let items = core
            .get_today_items("2026-12-28".to_string(), "2026-12-28T02:03:00Z".to_string())
            .expect("today");
        assert_eq!(items.len(), 1);
        assert!(!items[0].is_done_early);

        // 09:03 WIB == 02:03 UTC (way before 23:00 WIB == 16:00 UTC)
        core.record_occurrence(
            items[0].occurrence.id.clone(),
            OccurrenceStatus::Completed,
            None,
            String::new(),
            "2026-12-28T02:03:00Z".to_string(),
            7 * 3600,
            None,
        )
        .expect("complete early");

        let after = core
            .get_today_items("2026-12-28".to_string(), "2026-12-28T02:03:00Z".to_string())
            .expect("after");
        assert!(after[0].is_done_early);
    }

    #[test]
    fn deadline_mode_morning_2259_missed_after_2300_and_after_midnight() {
        use crate::models::TimeMode;

        // 1. Existing JSON without `time_mode` defaults to ByTime.
        let legacy_json = r#"{
            "pattern": { "EveryNDays": { "interval_days": 2, "at_time": { "hour": 23, "minute": 0 } } },
            "timezone": "Asia/Jakarta",
            "relative_to_last_completion": false,
            "grace_period_minutes": 0,
            "daily_success_threshold_pct": 80,
            "window_duration_minutes": 60
        }"#;
        let legacy_rule: RecurrenceRule =
            serde_json::from_str(legacy_json).expect("deserialize legacy rule");
        assert_eq!(legacy_rule.time_mode, TimeMode::ByTime);
        assert_eq!(format_rule_summary(&legacy_rule), "Every 2 days · by 23:00");

        // 2. Complete in morning (09:00 WIB == 02:00 UTC) => on time, NOT done early.
        let core = CadenceCore::open_in_memory().expect("db");
        let s = Schedule {
            id: "dl-1".to_string(),
            name: "Workout".to_string(),
            description: String::new(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 2,
                    at_time: TimeOfDay {
                        hour: 23,
                        minute: 0,
                    },
                },
                timezone: "Asia/Jakarta".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 0,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: TimeMode::ByTime,
            },
            reminders: vec![
                ReminderConfig {
                    id: "r_2h".to_string(),
                    offset_minutes: -120,
                    repeat_interval_minutes: None,
                    max_repeats: 0,
                    enabled: true,
                    full_screen_alarm: false,
                    sound_enabled: true,
                    vibrate_enabled: true,
                },
                ReminderConfig {
                    id: "r_30m".to_string(),
                    offset_minutes: -30,
                    repeat_interval_minutes: None,
                    max_repeats: 0,
                    enabled: true,
                    full_screen_alarm: false,
                    sound_enabled: true,
                    vibrate_enabled: true,
                },
            ],
            start_date: "2026-12-28".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        core.create_schedule(s, "2026-12-28T01:00:00Z".to_string())
            .expect("create");

        // Reminders anchored to 23:00 WIB (16:00 UTC) => 21:00 WIB (14:00 UTC) & 22:30 WIB (15:30 UTC).
        let alarms = core
            .get_upcoming_alarms("2026-12-28T01:00:00Z".to_string(), 5)
            .expect("alarms");
        assert!(alarms[0].trigger_at_utc.contains("2026-12-28T14:00:00Z"));
        assert!(alarms[1].trigger_at_utc.contains("2026-12-28T15:30:00Z"));

        // Morning completion at 09:00 WIB (02:00 UTC) is on time and cancels alarms.
        let items = core
            .get_today_items("2026-12-28".to_string(), "2026-12-28T02:00:00Z".to_string())
            .expect("items");
        core.record_occurrence(
            items[0].occurrence.id.clone(),
            OccurrenceStatus::Completed,
            None,
            String::new(),
            "2026-12-28T02:00:00Z".to_string(),
            7 * 3600,
            None,
        )
        .expect("complete morning");
        let after_morning = core
            .get_today_items("2026-12-28".to_string(), "2026-12-28T02:00:00Z".to_string())
            .expect("after morning");
        assert_eq!(
            after_morning[0].occurrence.status,
            OccurrenceStatus::Completed
        );
        assert!(!after_morning[0].is_done_early);

        // Dec 30 occurrence: complete at 22:59 WIB (15:59 UTC) => still on time.
        let dec30 = core
            .get_today_items("2026-12-30".to_string(), "2026-12-30T15:59:00Z".to_string())
            .expect("dec30");
        core.record_occurrence(
            dec30[0].occurrence.id.clone(),
            OccurrenceStatus::Completed,
            None,
            String::new(),
            "2026-12-30T15:59:00Z".to_string(),
            7 * 3600,
            None,
        )
        .expect("complete 22:59");
        let dec30_after = core
            .get_today_items("2026-12-30".to_string(), "2026-12-30T15:59:00Z".to_string())
            .expect("dec30 after");
        assert_eq!(
            dec30_after[0].occurrence.status,
            OccurrenceStatus::Completed
        );
        assert!(!dec30_after[0].is_done_early);

        // Jan 1 occurrence: past 23:00 WIB (at 23:01 WIB == 16:01 UTC) => Missed.
        core.sync_occurrences("2027-01-01T16:01:00Z".to_string(), 7)
            .expect("sync past deadline");
        let jan1 = core
            .get_today_items("2027-01-01".to_string(), "2027-01-01T16:01:00Z".to_string())
            .expect("jan1");
        assert_eq!(jan1[0].occurrence.status, OccurrenceStatus::Missed);

        // 3. Deadline after midnight (01:00 WIB with day_start_hour = 3).
        let core2 = CadenceCore::open_in_memory().expect("db2");
        let mut settings = core2.get_settings().expect("settings");
        settings.day_start_hour = 3;
        settings.default_timezone = "Asia/Jakarta".to_string();
        core2.save_settings(settings).expect("save");
        let late = Schedule {
            id: "dl-late".to_string(),
            name: "Late Journal".to_string(),
            description: String::new(),
            category: "Growth".to_string(),
            icon: "menu_book".to_string(),
            color_hex: "#4F46E5".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 1,
                    at_time: TimeOfDay { hour: 1, minute: 0 },
                },
                timezone: "Asia/Jakarta".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 0,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: TimeMode::ByTime,
            },
            reminders: Vec::new(),
            start_date: "2026-12-28".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::Medium,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        core2
            .create_schedule(late, "2026-12-28T01:00:00Z".to_string())
            .expect("create late");
        let dec28_late = core2
            .get_today_items("2026-12-28".to_string(), "2026-12-28T05:00:00Z".to_string())
            .expect("dec28 late");
        // Deadline for logical date 2026-12-28 is 2026-12-29 01:00 WIB == 2026-12-28T18:00:00Z.
        assert!(dec28_late[0]
            .occurrence
            .end_utc
            .contains("2026-12-28T18:00:00Z"));
        // Still pending at 2026-12-29 00:30 WIB (2026-12-28T17:30:00Z).
        core2
            .sync_occurrences("2026-12-28T17:30:00Z".to_string(), 7)
            .expect("sync before after-midnight deadline");
        let before_dl = core2
            .get_today_items("2026-12-28".to_string(), "2026-12-28T17:30:00Z".to_string())
            .expect("before_dl");
        assert_eq!(before_dl[0].occurrence.status, OccurrenceStatus::Pending);
        // Missed at 2026-12-29 01:05 WIB (2026-12-28T18:05:00Z).
        core2
            .sync_occurrences("2026-12-28T18:05:00Z".to_string(), 7)
            .expect("sync after after-midnight deadline");
        let after_dl = core2
            .get_today_items("2026-12-28".to_string(), "2026-12-28T18:05:00Z".to_string())
            .expect("after_dl");
        assert_eq!(after_dl[0].occurrence.status, OccurrenceStatus::Missed);
    }

    #[test]
    fn quiet_hours_and_upcoming_alarms_filter_correctly() {
        let core = CadenceCore::open_in_memory().expect("db");
        let mut settings = core.get_settings().expect("settings");
        settings.quiet_hours_enabled = true;
        settings.quiet_start_hour = 22;
        settings.quiet_end_hour = 7;
        core.save_settings(settings).expect("save settings");

        let tpls = core.list_templates("2026-01-01".to_string());
        let water = tpls
            .into_iter()
            .find(|t| t.id == "tpl_hydration")
            .expect("hydration template")
            .schedule;
        core.create_schedule(water, "2026-01-01T00:00:00Z".to_string())
            .expect("create water");

        let alarms = core
            .get_upcoming_alarms("2026-01-01T00:00:00Z".to_string(), 10)
            .expect("alarms");
        assert!(!alarms.is_empty());
        // First water alarm must be at 08:00 UTC (never during 22:00-07:00)
        assert!(alarms[0].trigger_at_utc.contains("T08:00:00Z"));
    }

    #[test]
    fn workout_progression_respects_all_sets_and_max_cap() {
        use crate::models::{ExerciseMetric, WorkoutExercise, WorkoutSetLog};
        use crate::workout_engine::{compute_suggested_target, format_last_session_label};

        let ex = WorkoutExercise {
            id: "ex-pushup".to_string(),
            schedule_id: "wo-1".to_string(),
            name: "Push-ups".to_string(),
            sort_order: 0,
            metric: ExerciseMetric::Reps,
            target_sets: 3,
            target_value: 6,
            rest_seconds: 60,
            progression_enabled: true,
            progression_start: 6,
            progression_max: 8,
            progression_step: 1,
        };

        // No previous session -> start at 6.
        let (start_target, _) = compute_suggested_target(&ex, &[]);
        assert_eq!(start_target, 6);

        // One set missed (6, 6, 5) -> stay at 6.
        let missed = vec![
            WorkoutSetLog {
                id: "1".into(),
                occurrence_id: "o1".into(),
                schedule_id: "wo-1".into(),
                exercise_id: "ex-pushup".into(),
                set_number: 1,
                actual_value: 6,
                target_value: 6,
                recorded_at_utc: "2026-01-01T06:00:00Z".into(),
            },
            WorkoutSetLog {
                id: "2".into(),
                occurrence_id: "o1".into(),
                schedule_id: "wo-1".into(),
                exercise_id: "ex-pushup".into(),
                set_number: 2,
                actual_value: 6,
                target_value: 6,
                recorded_at_utc: "2026-01-01T06:02:00Z".into(),
            },
            WorkoutSetLog {
                id: "3".into(),
                occurrence_id: "o1".into(),
                schedule_id: "wo-1".into(),
                exercise_id: "ex-pushup".into(),
                set_number: 3,
                actual_value: 5,
                target_value: 6,
                recorded_at_utc: "2026-01-01T06:04:00Z".into(),
            },
        ];
        let (stay, _) = compute_suggested_target(&ex, &missed);
        assert_eq!(stay, 6);

        // All sets hit at 6 -> suggest 7.
        let all_hit_6: Vec<WorkoutSetLog> = (1..=3)
            .map(|set_num| WorkoutSetLog {
                id: format!("h{set_num}"),
                occurrence_id: "o2".into(),
                schedule_id: "wo-1".into(),
                exercise_id: "ex-pushup".into(),
                set_number: set_num,
                actual_value: 6,
                target_value: 6,
                recorded_at_utc: "2026-01-03T06:00:00Z".into(),
            })
            .collect();
        let (next_7, _) = compute_suggested_target(&ex, &all_hit_6);
        assert_eq!(next_7, 7);

        // All sets hit at max 8 -> stay capped at 8.
        let all_hit_8: Vec<WorkoutSetLog> = (1..=3)
            .map(|set_num| WorkoutSetLog {
                id: format!("m{set_num}"),
                occurrence_id: "o3".into(),
                schedule_id: "wo-1".into(),
                exercise_id: "ex-pushup".into(),
                set_number: set_num,
                actual_value: 9,
                target_value: 8,
                recorded_at_utc: "2026-01-05T06:00:00Z".into(),
            })
            .collect();
        let (capped, _) = compute_suggested_target(&ex, &all_hit_8);
        assert_eq!(capped, 8);

        assert_eq!(
            format_last_session_label(ExerciseMetric::Reps, 6),
            "Last: 6 reps"
        );
        assert_eq!(
            format_last_session_label(ExerciseMetric::Reps, 1),
            "Last: 1 rep"
        );
        assert_eq!(
            format_last_session_label(ExerciseMetric::HoldSeconds, 5),
            "Last: 5s hold"
        );
    }

    #[test]
    fn workout_last_session_completion_streak_and_rest_timer() {
        use crate::models::{ExerciseMetric, WorkoutExercise};

        let core = CadenceCore::open_in_memory().expect("db");
        let workout = Schedule {
            id: "wo-prog".to_string(),
            name: "Bodyweight Strength".to_string(),
            description: String::new(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 2,
                    at_time: TimeOfDay { hour: 7, minute: 0 },
                },
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 60,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::ByTime,
            },
            reminders: Vec::new(),
            start_date: "2026-01-01".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        core.create_schedule(workout, "2026-01-01T00:00:00Z".to_string())
            .expect("create workout");

        let pushup = core
            .save_workout_exercise(WorkoutExercise {
                id: "ex-1".to_string(),
                schedule_id: "wo-prog".to_string(),
                name: "Push-up".to_string(),
                sort_order: 0,
                metric: ExerciseMetric::Reps,
                target_sets: 2,
                target_value: 6,
                rest_seconds: 60,
                progression_enabled: true,
                progression_start: 6,
                progression_max: 12,
                progression_step: 1,
            })
            .expect("save pushup");

        let day1 = core
            .get_today_items("2026-01-01".to_string(), "2026-01-01T06:00:00Z".to_string())
            .expect("day1");
        let occ1 = day1[0].occurrence.id.clone();

        let base_ms: i64 = 1_767_247_200_000;
        // Record set 1 of 2 -> should start 60s rest timer and NOT complete session yet.
        let r1 = core
            .record_workout_set(
                occ1.clone(),
                pushup.id.clone(),
                1,
                6,
                6,
                "2026-01-01T06:00:00Z".to_string(),
                0,
                base_ms,
            )
            .expect("set 1");
        assert!(!r1.session_just_completed);
        let timer = r1.rest_timer.expect("rest timer started");
        assert_eq!(timer.end_epoch_ms, base_ms + 60_000);
        assert_eq!(
            compute_rest_remaining_seconds(timer.end_epoch_ms, base_ms + 15_500),
            45
        );

        // Adjust +15s then -15s.
        let plus15 = core
            .adjust_rest_timer(15, base_ms)
            .expect("adjust +15")
            .expect("still active");
        assert_eq!(plus15.end_epoch_ms, base_ms + 75_000);
        let minus15 = core
            .adjust_rest_timer(-15, base_ms)
            .expect("adjust -15")
            .expect("still active");
        assert_eq!(minus15.end_epoch_ms, base_ms + 60_000);

        // Skip clears active rest timer.
        core.skip_rest_timer().expect("skip");
        assert!(core
            .get_active_rest_timer(base_ms)
            .expect("get timer")
            .is_none());

        // Record final set (set 2 of 2) -> completes session, marks occurrence Completed, updates streak, NO rest timer.
        let r2 = core
            .record_workout_set(
                occ1,
                pushup.id.clone(),
                2,
                6,
                6,
                "2026-01-01T06:02:00Z".to_string(),
                0,
                base_ms + 120_000,
            )
            .expect("set 2");
        assert!(r2.session_just_completed);
        assert!(r2.rest_timer.is_none());
        assert_eq!(r2.streak.expect("streak").current_streak, 1);

        let day1_after = core
            .get_today_items("2026-01-01".to_string(), "2026-01-01T06:02:00Z".to_string())
            .expect("day1 after");
        assert_eq!(day1_after[0].occurrence.status, OccurrenceStatus::Completed);

        // Next session (2026-01-03) shows "Last: 6 reps" and suggests 7 reps!
        let day3 = core
            .get_today_items("2026-01-03".to_string(), "2026-01-03T06:00:00Z".to_string())
            .expect("day3");
        let occ2 = day3[0].occurrence.id.clone();
        let s2 = core
            .get_workout_session(occ2, base_ms + 2 * 86_400_000)
            .expect("session 2");
        let ex_state = &s2.exercises[0];
        assert_eq!(ex_state.suggested_target, 7);
        assert_eq!(
            ex_state.sets[0].last_session_label.as_deref(),
            Some("Last: 6 reps")
        );
        assert_eq!(
            ex_state.sets[1].last_session_label.as_deref(),
            Some("Last: 6 reps")
        );
    }

    #[test]
    fn db_migration_v2_to_v3_preserves_existing_data() {
        let tmp = tempfile::NamedTempFile::new().expect("temp db");
        let path = tmp.path().to_str().expect("path").to_string();

        // Simulate an existing v2 database with a schedule and completed occurrence.
        {
            let conn = rusqlite::Connection::open(&path).expect("open raw");
            conn.execute_batch(
                "CREATE TABLE schema_meta (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
                 CREATE TABLE schedules (
                    id TEXT PRIMARY KEY NOT NULL,
                    name TEXT NOT NULL,
                    description TEXT NOT NULL DEFAULT '',
                    category TEXT NOT NULL DEFAULT 'General',
                    icon TEXT NOT NULL DEFAULT 'check_circle',
                    color_hex TEXT NOT NULL DEFAULT '#4F46E5',
                    target_json TEXT NOT NULL,
                    rule_json TEXT NOT NULL,
                    reminders_json TEXT NOT NULL DEFAULT '[]',
                    start_date TEXT NOT NULL,
                    end_date TEXT,
                    end_after_count INTEGER,
                    priority TEXT NOT NULL,
                    status TEXT NOT NULL,
                    chain_next_schedule_id TEXT,
                    rule_version INTEGER NOT NULL DEFAULT 1,
                    created_at_utc TEXT NOT NULL,
                    updated_at_utc TEXT NOT NULL
                 );
                 CREATE TABLE occurrences (
                    id TEXT PRIMARY KEY NOT NULL,
                    schedule_id TEXT NOT NULL,
                    rule_version INTEGER NOT NULL,
                    start_utc TEXT NOT NULL,
                    end_utc TEXT NOT NULL,
                    logical_date TEXT NOT NULL,
                    status TEXT NOT NULL,
                    recorded_value REAL,
                    note TEXT NOT NULL DEFAULT '',
                    rescheduled_from_utc TEXT,
                    is_skipped_reason TEXT,
                    completed_at_utc TEXT
                 );
                 CREATE TABLE logs (
                    id TEXT PRIMARY KEY NOT NULL,
                    schedule_id TEXT NOT NULL,
                    occurrence_id TEXT,
                    timestamp_utc TEXT NOT NULL,
                    tz_offset_seconds INTEGER NOT NULL,
                    status TEXT NOT NULL,
                    value REAL,
                    note TEXT NOT NULL DEFAULT ''
                 );
                 CREATE TABLE exceptions (
                    id TEXT PRIMARY KEY NOT NULL,
                    schedule_id TEXT,
                    date TEXT NOT NULL,
                    reason TEXT NOT NULL DEFAULT '',
                    is_vacation INTEGER NOT NULL DEFAULT 0
                 );
                 CREATE TABLE settings (
                    id INTEGER PRIMARY KEY CHECK (id = 1),
                    json_value TEXT NOT NULL
                 );
                 INSERT INTO schema_meta VALUES ('schema_version', '2');
                 INSERT INTO schedules VALUES (
                    'legacy-wo', 'Legacy Workout', 'Old notes', 'Fitness', 'fitness_center',
                    '#10B981', '\"YesNo\"',
                    '{\"pattern\":{\"EveryNDays\":{\"interval_days\":2,\"at_time\":{\"hour\":6,\"minute\":0}}},\"timezone\":\"UTC\",\"relative_to_last_completion\":false,\"grace_period_minutes\":60,\"daily_success_threshold_pct\":80,\"window_duration_minutes\":60,\"time_mode\":\"ByTime\"}',
                    '[]', '2026-01-01', NULL, NULL, '\"High\"', '\"Active\"', NULL, 1,
                    '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z'
                 );
                 INSERT INTO occurrences VALUES (
                    'legacy-occ', 'legacy-wo', 1, '2026-01-01T00:00:00Z', '2026-01-01T06:00:00Z',
                    '2026-01-01', '\"Completed\"', NULL, 'Great session', NULL, NULL, '2026-01-01T05:30:00Z'
                 );",
            )
            .expect("seed v2 db");
        }

        // Open with CadenceCore to trigger migration v2 -> v3.
        let core = CadenceCore::open(path.clone()).expect("open migrated");
        let schedules = core.list_schedules(true).expect("list schedules");
        assert_eq!(schedules.len(), 1);
        assert_eq!(schedules[0].name, "Legacy Workout");
        let streak = core
            .get_streak("legacy-wo".to_string())
            .expect("legacy streak");
        assert_eq!(streak.total_completed, 1);

        // New workout tables work immediately after migration.
        let saved = core
            .save_workout_exercise(crate::models::WorkoutExercise {
                id: "mig-ex".to_string(),
                schedule_id: "legacy-wo".to_string(),
                name: "Plank".to_string(),
                sort_order: 0,
                metric: crate::models::ExerciseMetric::HoldSeconds,
                target_sets: 3,
                target_value: 30,
                rest_seconds: 60,
                progression_enabled: false,
                progression_start: 30,
                progression_max: 60,
                progression_step: 5,
            })
            .expect("save exercise on migrated db");
        assert_eq!(saved.name, "Plank");
        assert_eq!(
            core.list_workout_exercises("legacy-wo".to_string())
                .expect("list ex")
                .len(),
            1
        );
    }

    #[test]
    fn export_import_round_trip_preserves_schedules_logs_workouts_and_streaks() {
        use crate::models::{ExerciseMetric, WorkoutExercise};

        let src = CadenceCore::open_in_memory().expect("src db");
        let mut settings = src.get_settings().expect("settings");
        settings.week_start = crate::models::Weekday::Sunday;
        settings.theme_mode = "dark".to_string();
        src.save_settings(settings.clone()).expect("save settings");

        let workout = Schedule {
            id: "wo-backup".to_string(),
            name: "Morning Strength".to_string(),
            description: "Full body".to_string(),
            category: "Fitness".to_string(),
            icon: "fitness_center".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 2,
                    at_time: TimeOfDay { hour: 7, minute: 0 },
                },
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 60,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::ByTime,
            },
            reminders: Vec::new(),
            start_date: "2026-01-01".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        src.create_schedule(workout, "2026-01-01T00:00:00Z".to_string())
            .expect("create workout");
        src.save_workout_exercise(WorkoutExercise {
            id: "ex-b1".to_string(),
            schedule_id: "wo-backup".to_string(),
            name: "Push-up".to_string(),
            sort_order: 0,
            metric: ExerciseMetric::Reps,
            target_sets: 2,
            target_value: 6,
            rest_seconds: 60,
            progression_enabled: true,
            progression_start: 6,
            progression_max: 12,
            progression_step: 1,
        })
        .expect("save ex");

        let day1 = src
            .get_today_items("2026-01-01".to_string(), "2026-01-01T06:00:00Z".to_string())
            .expect("day1");
        let occ1 = day1[0].occurrence.id.clone();
        src.record_workout_set(
            occ1.clone(),
            "ex-b1".to_string(),
            1,
            6,
            6,
            "2026-01-01T06:00:00Z".to_string(),
            0,
            1_767_247_200_000,
        )
        .expect("set 1");
        src.record_workout_set(
            occ1.clone(),
            "ex-b1".to_string(),
            2,
            6,
            6,
            "2026-01-01T06:02:00Z".to_string(),
            0,
            1_767_247_320_000,
        )
        .expect("set 2");

        let src_schedules = src.list_schedules(true).expect("src schedules");
        let src_exercises = src
            .list_workout_exercises("wo-backup".to_string())
            .expect("src exercises");
        let src_streak = src.get_streak("wo-backup".to_string()).expect("src streak");
        let src_logs = src.db.lock().expect("lock").list_all_logs().expect("logs");
        let src_csv = src.export_csv().expect("src csv");

        let json = src
            .export_backup_json("2026-01-02T00:00:00Z".to_string())
            .expect("export");

        let dst = CadenceCore::open_in_memory().expect("dst db");
        let preview = dst
            .validate_backup_json(json.clone())
            .expect("validate preview");
        assert_eq!(preview.schedule_count, 1);
        assert_eq!(preview.log_count, 1);
        assert_eq!(preview.workout_exercise_count, 1);
        assert_eq!(preview.workout_set_log_count, 2);

        dst.import_backup_json(json).expect("import");

        assert_eq!(dst.get_settings().expect("dst settings"), settings);
        assert_eq!(dst.list_schedules(true).expect("dst sched"), src_schedules);
        assert_eq!(
            dst.list_workout_exercises("wo-backup".to_string())
                .expect("dst ex"),
            src_exercises
        );
        assert_eq!(
            dst.get_streak("wo-backup".to_string()).expect("dst streak"),
            src_streak
        );
        let dst_logs = dst.db.lock().expect("lock").list_all_logs().expect("logs");
        assert_eq!(dst_logs, src_logs);
        assert_eq!(dst.export_csv().expect("dst csv"), src_csv);
    }

    #[test]
    fn import_corrupted_or_invalid_backup_leaves_existing_data_untouched() {
        let core = CadenceCore::open_in_memory().expect("db");
        let existing = Schedule {
            id: "keep-me".to_string(),
            name: "Existing Habit".to_string(),
            description: "Do not lose".to_string(),
            category: "General".to_string(),
            icon: "check_circle".to_string(),
            color_hex: "#4F46E5".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 1,
                    at_time: TimeOfDay { hour: 8, minute: 0 },
                },
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 60,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::ByTime,
            },
            reminders: Vec::new(),
            start_date: "2026-01-01".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::Medium,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        core.create_schedule(existing, "2026-01-01T00:00:00Z".to_string())
            .expect("create");
        let day1 = core
            .get_today_items("2026-01-01".to_string(), "2026-01-01T06:00:00Z".to_string())
            .expect("day1");
        core.record_occurrence(
            day1[0].occurrence.id.clone(),
            OccurrenceStatus::Completed,
            None,
            "Kept log".to_string(),
            "2026-01-01T07:00:00Z".to_string(),
            0,
            None,
        )
        .expect("complete");

        let before_schedules = core.list_schedules(true).expect("before schedules");
        let before_streak = core
            .get_streak("keep-me".to_string())
            .expect("before streak");

        // 1. Malformed JSON
        assert!(core.validate_backup_json("{broken".to_string()).is_err());
        assert!(core.import_backup_json("{broken".to_string()).is_err());

        // 2. Future schema version
        let future_json = core
            .export_backup_json("2026-01-01T08:00:00Z".to_string())
            .expect("export")
            .replace("\"schema_version\": 3", "\"schema_version\": 99");
        assert!(core.validate_backup_json(future_json.clone()).is_err());
        assert!(core.import_backup_json(future_json).is_err());

        // 3. Broken occurrence -> schedule reference
        let broken_ref = core
            .export_backup_json("2026-01-01T08:00:00Z".to_string())
            .expect("export")
            .replace(
                "\"schedule_id\": \"keep-me\"",
                "\"schedule_id\": \"ghost-id\"",
            );
        assert!(core.validate_backup_json(broken_ref.clone()).is_err());
        assert!(core.import_backup_json(broken_ref).is_err());

        // Existing data must be completely untouched.
        assert_eq!(core.list_schedules(true).expect("after"), before_schedules);
        assert_eq!(
            core.get_streak("keep-me".to_string())
                .expect("after streak"),
            before_streak
        );
    }

    #[test]
    fn export_import_round_trip_preserves_streak_and_freeze_exactly() {
        let src = CadenceCore::open_in_memory().expect("src db");
        let daily = Schedule {
            id: "freeze-habit".to_string(),
            name: "Daily Mobility".to_string(),
            description: "10 min stretch".to_string(),
            category: "Health".to_string(),
            icon: "self_improvement".to_string(),
            color_hex: "#10B981".to_string(),
            target: TargetSpec::YesNo,
            rule: RecurrenceRule {
                pattern: RecurrencePattern::EveryNDays {
                    interval_days: 1,
                    at_time: TimeOfDay { hour: 8, minute: 0 },
                },
                timezone: "UTC".to_string(),
                relative_to_last_completion: false,
                grace_period_minutes: 60,
                daily_success_threshold_pct: 80,
                window_duration_minutes: 60,
                time_mode: crate::models::TimeMode::ByTime,
            },
            reminders: Vec::new(),
            start_date: "2026-01-01".to_string(),
            end_date: None,
            end_after_count: None,
            priority: Priority::High,
            status: ScheduleStatus::Active,
            chain_next_schedule_id: None,
            rule_version: 1,
            created_at_utc: String::new(),
            updated_at_utc: String::new(),
        };
        src.create_schedule(daily, "2026-01-01T00:00:00Z".to_string())
            .expect("create");

        // Complete 7 consecutive days (Jan 1..=Jan 7) to earn 1 freeze.
        for day in 1..=7u32 {
            let date = format!("2026-01-{day:02}");
            let ts = format!("{date}T07:00:00Z");
            let items = src.get_today_items(date, ts.clone()).expect("items");
            src.record_occurrence(
                items[0].occurrence.id.clone(),
                OccurrenceStatus::Completed,
                None,
                format!("Day {day} done"),
                ts,
                0,
                None,
            )
            .expect("complete day");
        }

        // Miss Jan 8 -> auto-consumes the earned freeze.
        let jan8_items = src
            .get_today_items("2026-01-08".to_string(), "2026-01-09T10:00:00Z".to_string())
            .expect("jan8");
        src.record_occurrence(
            jan8_items[0].occurrence.id.clone(),
            OccurrenceStatus::Missed,
            None,
            "Missed day 8".to_string(),
            "2026-01-09T10:00:00Z".to_string(),
            0,
            None,
        )
        .expect("miss jan8");

        // Complete Jan 9 -> streak continues thanks to freeze.
        let jan9_items = src
            .get_today_items("2026-01-09".to_string(), "2026-01-09T11:00:00Z".to_string())
            .expect("jan9");
        src.record_occurrence(
            jan9_items[0].occurrence.id.clone(),
            OccurrenceStatus::Completed,
            None,
            "Back on track".to_string(),
            "2026-01-09T11:00:00Z".to_string(),
            0,
            None,
        )
        .expect("complete jan9");

        let src_streak = src
            .get_streak("freeze-habit".to_string())
            .expect("src streak");
        assert_eq!(src_streak.freezes_used_total, 1);
        assert_eq!(
            src_streak.last_freeze_used_date.as_deref(),
            Some("2026-01-08")
        );
        assert!(src_streak.current_streak >= 8);

        let src_schedules = src.list_schedules(true).expect("src schedules");
        let src_logs = src.db.lock().expect("lock").list_all_logs().expect("logs");

        let json = src
            .export_backup_json("2026-01-09T12:00:00Z".to_string())
            .expect("export");

        let dst = CadenceCore::open_in_memory().expect("dst db");
        dst.import_backup_json(json).expect("import");

        assert_eq!(dst.list_schedules(true).expect("dst sched"), src_schedules);
        assert_eq!(
            dst.db.lock().expect("lock").list_all_logs().expect("logs"),
            src_logs
        );
        let dst_streak = dst
            .get_streak("freeze-habit".to_string())
            .expect("dst streak");
        assert_eq!(dst_streak, src_streak);
        assert_eq!(dst_streak.freezes_available, src_streak.freezes_available);
        assert_eq!(dst_streak.freezes_used_total, 1);
        assert_eq!(
            dst_streak.last_freeze_used_date.as_deref(),
            Some("2026-01-08")
        );
    }
}
