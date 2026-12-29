use rusqlite::{params, Connection, OptionalExtension};

use crate::error::{CoreError, CoreResult};
use crate::models::{
    ActiveRestTimer, AppSettings, ExerciseMetric, LogEntry, Occurrence, OccurrenceStatus, Priority,
    RecurrenceRule, Schedule, ScheduleException, ScheduleStatus, TargetSpec, WorkoutExercise,
    WorkoutSetLog,
};

pub const CURRENT_SCHEMA_VERSION: u32 = 3;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open_file(path: &str) -> CoreResult<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.configure_and_migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.configure_and_migrate()?;
        Ok(db)
    }

    fn configure_and_migrate(&self) -> CoreResult<()> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;

        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_meta (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            );",
        )?;

        let version: u32 = self
            .conn
            .query_row(
                "SELECT value FROM schema_meta WHERE key = 'schema_version'",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);

        if version < 1 {
            self.migrate_v1()?;
        }
        if version < 2 {
            self.migrate_v2()?;
        }
        if version < 3 {
            self.migrate_v3()?;
        }

        Ok(())
    }

    fn migrate_v3(&self) -> CoreResult<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS workout_exercises (
                id TEXT PRIMARY KEY NOT NULL,
                schedule_id TEXT NOT NULL,
                name TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                metric TEXT NOT NULL,
                target_sets INTEGER NOT NULL DEFAULT 3,
                target_value INTEGER NOT NULL DEFAULT 10,
                rest_seconds INTEGER NOT NULL DEFAULT 60,
                progression_enabled INTEGER NOT NULL DEFAULT 0,
                progression_start INTEGER NOT NULL DEFAULT 0,
                progression_max INTEGER NOT NULL DEFAULT 0,
                progression_step INTEGER NOT NULL DEFAULT 1,
                FOREIGN KEY (schedule_id) REFERENCES schedules(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_workout_ex_schedule ON workout_exercises(schedule_id, sort_order);

            CREATE TABLE IF NOT EXISTS workout_set_logs (
                id TEXT PRIMARY KEY NOT NULL,
                occurrence_id TEXT NOT NULL,
                schedule_id TEXT NOT NULL,
                exercise_id TEXT NOT NULL,
                set_number INTEGER NOT NULL,
                actual_value INTEGER NOT NULL,
                target_value INTEGER NOT NULL,
                recorded_at_utc TEXT NOT NULL,
                UNIQUE(occurrence_id, exercise_id, set_number),
                FOREIGN KEY (occurrence_id) REFERENCES occurrences(id) ON DELETE CASCADE,
                FOREIGN KEY (schedule_id) REFERENCES schedules(id) ON DELETE CASCADE,
                FOREIGN KEY (exercise_id) REFERENCES workout_exercises(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_workout_logs_occ ON workout_set_logs(occurrence_id);
            CREATE INDEX IF NOT EXISTS idx_workout_logs_ex_ts ON workout_set_logs(exercise_id, recorded_at_utc);

            CREATE TABLE IF NOT EXISTS active_rest_timer (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                occurrence_id TEXT NOT NULL,
                exercise_id TEXT NOT NULL,
                exercise_name TEXT NOT NULL,
                set_number INTEGER NOT NULL,
                duration_seconds INTEGER NOT NULL,
                end_epoch_ms INTEGER NOT NULL
            );

            INSERT OR REPLACE INTO schema_meta (key, value) VALUES ('schema_version', '3');",
        )?;
        tx.commit()?;
        Ok(())
    }

    fn migrate_v2(&self) -> CoreResult<()> {
        let tx = self.conn.unchecked_transaction()?;
        let has_col: bool = {
            let mut stmt = tx.prepare("PRAGMA table_info(occurrences)")?;
            let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
            let mut found = false;
            for name in names.flatten() {
                if name == "completed_at_utc" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_col {
            tx.execute_batch("ALTER TABLE occurrences ADD COLUMN completed_at_utc TEXT;")?;
        }
        tx.execute(
            "INSERT OR REPLACE INTO schema_meta (key, value) VALUES ('schema_version', '2')",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn migrate_v1(&self) -> CoreResult<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS schedules (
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

            CREATE TABLE IF NOT EXISTS occurrences (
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
                FOREIGN KEY (schedule_id) REFERENCES schedules(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_occ_logical_date ON occurrences(logical_date);
            CREATE INDEX IF NOT EXISTS idx_occ_schedule_start ON occurrences(schedule_id, start_utc);

            CREATE TABLE IF NOT EXISTS logs (
                id TEXT PRIMARY KEY NOT NULL,
                schedule_id TEXT NOT NULL,
                occurrence_id TEXT,
                timestamp_utc TEXT NOT NULL,
                tz_offset_seconds INTEGER NOT NULL,
                status TEXT NOT NULL,
                value REAL,
                note TEXT NOT NULL DEFAULT '',
                FOREIGN KEY (schedule_id) REFERENCES schedules(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_logs_schedule_ts ON logs(schedule_id, timestamp_utc);

            CREATE TABLE IF NOT EXISTS exceptions (
                id TEXT PRIMARY KEY NOT NULL,
                schedule_id TEXT,
                date TEXT NOT NULL,
                reason TEXT NOT NULL DEFAULT '',
                is_vacation INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (schedule_id) REFERENCES schedules(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                json_value TEXT NOT NULL
            );

            INSERT OR REPLACE INTO schema_meta (key, value) VALUES ('schema_version', '1');",
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_settings(&self) -> CoreResult<AppSettings> {
        let json: Option<String> = self
            .conn
            .query_row("SELECT json_value FROM settings WHERE id = 1", [], |row| {
                row.get(0)
            })
            .optional()?;
        match json {
            Some(j) => Ok(serde_json::from_str(&j)?),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> CoreResult<()> {
        let json = serde_json::to_string(settings)?;
        self.conn.execute(
            "INSERT INTO settings (id, json_value) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET json_value = excluded.json_value",
            params![json],
        )?;
        Ok(())
    }

    pub fn upsert_schedule(&self, schedule: &Schedule) -> CoreResult<()> {
        let target_json = serde_json::to_string(&schedule.target)?;
        let rule_json = serde_json::to_string(&schedule.rule)?;
        let reminders_json = serde_json::to_string(&schedule.reminders)?;
        let priority = serde_json::to_string(&schedule.priority)?;
        let status = serde_json::to_string(&schedule.status)?;

        self.conn.execute(
            "INSERT INTO schedules (
                id, name, description, category, icon, color_hex,
                target_json, rule_json, reminders_json,
                start_date, end_date, end_after_count,
                priority, status, chain_next_schedule_id, rule_version,
                created_at_utc, updated_at_utc
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                description = excluded.description,
                category = excluded.category,
                icon = excluded.icon,
                color_hex = excluded.color_hex,
                target_json = excluded.target_json,
                rule_json = excluded.rule_json,
                reminders_json = excluded.reminders_json,
                start_date = excluded.start_date,
                end_date = excluded.end_date,
                end_after_count = excluded.end_after_count,
                priority = excluded.priority,
                status = excluded.status,
                chain_next_schedule_id = excluded.chain_next_schedule_id,
                rule_version = excluded.rule_version,
                updated_at_utc = excluded.updated_at_utc",
            params![
                schedule.id,
                schedule.name,
                schedule.description,
                schedule.category,
                schedule.icon,
                schedule.color_hex,
                target_json,
                rule_json,
                reminders_json,
                schedule.start_date,
                schedule.end_date,
                schedule.end_after_count,
                priority,
                status,
                schedule.chain_next_schedule_id,
                schedule.rule_version,
                schedule.created_at_utc,
                schedule.updated_at_utc,
            ],
        )?;
        Ok(())
    }

    pub fn get_schedule(&self, id: &str) -> CoreResult<Option<Schedule>> {
        self.conn
            .query_row(
                "SELECT id, name, description, category, icon, color_hex,
                        target_json, rule_json, reminders_json,
                        start_date, end_date, end_after_count,
                        priority, status, chain_next_schedule_id, rule_version,
                        created_at_utc, updated_at_utc
                 FROM schedules WHERE id = ?1",
                params![id],
                row_to_schedule,
            )
            .optional()?
            .transpose()
    }

    pub fn list_schedules(&self, include_archived: bool) -> CoreResult<Vec<Schedule>> {
        let sql = if include_archived {
            "SELECT id, name, description, category, icon, color_hex,
                    target_json, rule_json, reminders_json,
                    start_date, end_date, end_after_count,
                    priority, status, chain_next_schedule_id, rule_version,
                    created_at_utc, updated_at_utc
             FROM schedules ORDER BY name ASC"
        } else {
            "SELECT id, name, description, category, icon, color_hex,
                    target_json, rule_json, reminders_json,
                    start_date, end_date, end_after_count,
                    priority, status, chain_next_schedule_id, rule_version,
                    created_at_utc, updated_at_utc
             FROM schedules WHERE status != '\"Archived\"' ORDER BY name ASC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], row_to_schedule)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn delete_schedule(&self, id: &str) -> CoreResult<()> {
        let affected = self
            .conn
            .execute("DELETE FROM schedules WHERE id = ?1", params![id])?;
        if affected == 0 {
            return Err(CoreError::NotFound {
                detail: format!("Schedule '{id}' not found"),
            });
        }
        Ok(())
    }

    /// Insert occurrence if missing (preserves already logged/modified occurrences).
    pub fn insert_occurrence_ignore(&self, occ: &Occurrence) -> CoreResult<()> {
        let status = serde_json::to_string(&occ.status)?;
        self.conn.execute(
            "INSERT OR IGNORE INTO occurrences (
                id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                completed_at_utc
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                occ.id,
                occ.schedule_id,
                occ.rule_version,
                occ.start_utc,
                occ.end_utc,
                occ.logical_date,
                status,
                occ.recorded_value,
                occ.note,
                occ.rescheduled_from_utc,
                occ.is_skipped_reason,
                occ.completed_at_utc,
            ],
        )?;
        Ok(())
    }

    pub fn upsert_occurrence(&self, occ: &Occurrence) -> CoreResult<()> {
        let status = serde_json::to_string(&occ.status)?;
        self.conn.execute(
            "INSERT INTO occurrences (
                id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                completed_at_utc
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                start_utc = excluded.start_utc,
                end_utc = excluded.end_utc,
                logical_date = excluded.logical_date,
                status = excluded.status,
                recorded_value = excluded.recorded_value,
                note = excluded.note,
                rescheduled_from_utc = excluded.rescheduled_from_utc,
                is_skipped_reason = excluded.is_skipped_reason,
                completed_at_utc = excluded.completed_at_utc",
            params![
                occ.id,
                occ.schedule_id,
                occ.rule_version,
                occ.start_utc,
                occ.end_utc,
                occ.logical_date,
                status,
                occ.recorded_value,
                occ.note,
                occ.rescheduled_from_utc,
                occ.is_skipped_reason,
                occ.completed_at_utc,
            ],
        )?;
        Ok(())
    }

    /// Delete only future pending occurrences for a schedule (never touches completed/skipped/missed history).
    pub fn delete_pending_future_occurrences(
        &self,
        schedule_id: &str,
        from_utc: &str,
    ) -> CoreResult<()> {
        self.conn.execute(
            "DELETE FROM occurrences
             WHERE schedule_id = ?1 AND status = '\"Pending\"' AND start_utc >= ?2",
            params![schedule_id, from_utc],
        )?;
        Ok(())
    }

    /// Delete all pending occurrences for a schedule (used when rule or start_date changes).
    /// Completed, partial, skipped, and missed history is always preserved.
    pub fn delete_all_pending_occurrences(&self, schedule_id: &str) -> CoreResult<()> {
        self.conn.execute(
            "DELETE FROM occurrences
             WHERE schedule_id = ?1 AND status = '\"Pending\"'",
            params![schedule_id],
        )?;
        Ok(())
    }

    pub fn get_occurrence(&self, id: &str) -> CoreResult<Option<Occurrence>> {
        self.conn
            .query_row(
                "SELECT id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                        status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                        completed_at_utc
                 FROM occurrences WHERE id = ?1",
                params![id],
                row_to_occurrence,
            )
            .optional()?
            .transpose()
    }

    pub fn list_occurrences_for_date(&self, logical_date: &str) -> CoreResult<Vec<Occurrence>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                    status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                    completed_at_utc
             FROM occurrences WHERE logical_date = ?1 ORDER BY start_utc ASC",
        )?;
        let rows = stmt.query_map(params![logical_date], row_to_occurrence)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn list_occurrences_in_date_range(
        &self,
        start_date: &str,
        end_date: &str,
    ) -> CoreResult<Vec<Occurrence>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                    status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                    completed_at_utc
             FROM occurrences
             WHERE logical_date >= ?1 AND logical_date <= ?2
             ORDER BY start_utc ASC",
        )?;
        let rows = stmt.query_map(params![start_date, end_date], row_to_occurrence)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn list_occurrences_for_schedule(&self, schedule_id: &str) -> CoreResult<Vec<Occurrence>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                    status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                    completed_at_utc
             FROM occurrences WHERE schedule_id = ?1 ORDER BY start_utc ASC",
        )?;
        let rows = stmt.query_map(params![schedule_id], row_to_occurrence)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn list_all_occurrences(&self) -> CoreResult<Vec<Occurrence>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                    status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                    completed_at_utc
             FROM occurrences ORDER BY start_utc ASC",
        )?;
        let rows = stmt.query_map([], row_to_occurrence)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn insert_log(&self, log: &LogEntry) -> CoreResult<()> {
        let status = serde_json::to_string(&log.status)?;
        self.conn.execute(
            "INSERT INTO logs (
                id, schedule_id, occurrence_id, timestamp_utc, tz_offset_seconds,
                status, value, note
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                log.id,
                log.schedule_id,
                log.occurrence_id,
                log.timestamp_utc,
                log.tz_offset_seconds,
                status,
                log.value,
                log.note,
            ],
        )?;
        Ok(())
    }

    pub fn list_all_logs(&self) -> CoreResult<Vec<LogEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, occurrence_id, timestamp_utc, tz_offset_seconds,
                    status, value, note
             FROM logs ORDER BY timestamp_utc ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let status_s: String = row.get(5)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i32>(4)?,
                status_s,
                row.get::<_, Option<f64>>(6)?,
                row.get::<_, String>(7)?,
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (
                id,
                schedule_id,
                occurrence_id,
                timestamp_utc,
                tz_offset_seconds,
                status_s,
                value,
                note,
            ) = r?;
            let status: OccurrenceStatus = serde_json::from_str(&status_s)?;
            out.push(LogEntry {
                id,
                schedule_id,
                occurrence_id,
                timestamp_utc,
                tz_offset_seconds,
                status,
                value,
                note,
            });
        }
        Ok(out)
    }

    pub fn last_completed_date_for_schedule(
        &self,
        schedule_id: &str,
    ) -> CoreResult<Option<String>> {
        self.conn
            .query_row(
                "SELECT logical_date FROM occurrences
                 WHERE schedule_id = ?1 AND status = '\"Completed\"'
                 ORDER BY logical_date DESC LIMIT 1",
                params![schedule_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(CoreError::from)
    }

    pub fn upsert_exception(&self, ex: &ScheduleException) -> CoreResult<()> {
        self.conn.execute(
            "INSERT INTO exceptions (id, schedule_id, date, reason, is_vacation)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(id) DO UPDATE SET
                schedule_id = excluded.schedule_id,
                date = excluded.date,
                reason = excluded.reason,
                is_vacation = excluded.is_vacation",
            params![
                ex.id,
                ex.schedule_id,
                ex.date,
                ex.reason,
                i32::from(ex.is_vacation)
            ],
        )?;
        Ok(())
    }

    pub fn delete_exception(&self, id: &str) -> CoreResult<()> {
        self.conn
            .execute("DELETE FROM exceptions WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_exceptions(&self) -> CoreResult<Vec<ScheduleException>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, date, reason, is_vacation FROM exceptions ORDER BY date ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let vac: i32 = row.get(4)?;
            Ok(ScheduleException {
                id: row.get(0)?,
                schedule_id: row.get(1)?,
                date: row.get(2)?,
                reason: row.get(3)?,
                is_vacation: vac != 0,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn replace_all_from_backup(
        &self,
        settings: &AppSettings,
        schedules: &[Schedule],
        occurrences: &[Occurrence],
        logs: &[LogEntry],
        exceptions: &[ScheduleException],
        workout_exercises: &[WorkoutExercise],
        workout_set_logs: &[WorkoutSetLog],
    ) -> CoreResult<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute_batch(
            "DELETE FROM workout_set_logs;
             DELETE FROM workout_exercises;
             DELETE FROM active_rest_timer;
             DELETE FROM logs;
             DELETE FROM occurrences;
             DELETE FROM exceptions;
             DELETE FROM schedules;",
        )?;

        let settings_json = serde_json::to_string(settings)?;
        tx.execute(
            "INSERT INTO settings (id, json_value) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET json_value = excluded.json_value",
            params![settings_json],
        )?;

        for s in schedules {
            tx.execute(
                "INSERT INTO schedules (
                    id, name, description, category, icon, color_hex,
                    target_json, rule_json, reminders_json,
                    start_date, end_date, end_after_count,
                    priority, status, chain_next_schedule_id, rule_version,
                    created_at_utc, updated_at_utc
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
                params![
                    s.id,
                    s.name,
                    s.description,
                    s.category,
                    s.icon,
                    s.color_hex,
                    serde_json::to_string(&s.target)?,
                    serde_json::to_string(&s.rule)?,
                    serde_json::to_string(&s.reminders)?,
                    s.start_date,
                    s.end_date,
                    s.end_after_count,
                    serde_json::to_string(&s.priority)?,
                    serde_json::to_string(&s.status)?,
                    s.chain_next_schedule_id,
                    s.rule_version,
                    s.created_at_utc,
                    s.updated_at_utc,
                ],
            )?;
        }

        for o in occurrences {
            tx.execute(
                "INSERT INTO occurrences (
                    id, schedule_id, rule_version, start_utc, end_utc, logical_date,
                    status, recorded_value, note, rescheduled_from_utc, is_skipped_reason,
                    completed_at_utc
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    o.id,
                    o.schedule_id,
                    o.rule_version,
                    o.start_utc,
                    o.end_utc,
                    o.logical_date,
                    serde_json::to_string(&o.status)?,
                    o.recorded_value,
                    o.note,
                    o.rescheduled_from_utc,
                    o.is_skipped_reason,
                    o.completed_at_utc,
                ],
            )?;
        }

        for l in logs {
            tx.execute(
                "INSERT INTO logs (
                    id, schedule_id, occurrence_id, timestamp_utc, tz_offset_seconds,
                    status, value, note
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    l.id,
                    l.schedule_id,
                    l.occurrence_id,
                    l.timestamp_utc,
                    l.tz_offset_seconds,
                    serde_json::to_string(&l.status)?,
                    l.value,
                    l.note,
                ],
            )?;
        }

        for ex in exceptions {
            tx.execute(
                "INSERT INTO exceptions (id, schedule_id, date, reason, is_vacation)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    ex.id,
                    ex.schedule_id,
                    ex.date,
                    ex.reason,
                    i32::from(ex.is_vacation)
                ],
            )?;
        }

        for we in workout_exercises {
            tx.execute(
                "INSERT INTO workout_exercises (
                    id, schedule_id, name, sort_order, metric, target_sets, target_value,
                    rest_seconds, progression_enabled, progression_start, progression_max,
                    progression_step
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    we.id,
                    we.schedule_id,
                    we.name,
                    we.sort_order,
                    serde_json::to_string(&we.metric)?,
                    we.target_sets,
                    we.target_value,
                    we.rest_seconds,
                    i32::from(we.progression_enabled),
                    we.progression_start,
                    we.progression_max,
                    we.progression_step,
                ],
            )?;
        }

        for wl in workout_set_logs {
            tx.execute(
                "INSERT INTO workout_set_logs (
                    id, occurrence_id, schedule_id, exercise_id, set_number,
                    actual_value, target_value, recorded_at_utc
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    wl.id,
                    wl.occurrence_id,
                    wl.schedule_id,
                    wl.exercise_id,
                    wl.set_number,
                    wl.actual_value,
                    wl.target_value,
                    wl.recorded_at_utc,
                ],
            )?;
        }

        tx.commit()?;
        Ok(())
    }

    pub fn upsert_workout_exercise(&self, ex: &WorkoutExercise) -> CoreResult<()> {
        let metric = serde_json::to_string(&ex.metric)?;
        self.conn.execute(
            "INSERT INTO workout_exercises (
                id, schedule_id, name, sort_order, metric, target_sets, target_value,
                rest_seconds, progression_enabled, progression_start, progression_max,
                progression_step
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                sort_order = excluded.sort_order,
                metric = excluded.metric,
                target_sets = excluded.target_sets,
                target_value = excluded.target_value,
                rest_seconds = excluded.rest_seconds,
                progression_enabled = excluded.progression_enabled,
                progression_start = excluded.progression_start,
                progression_max = excluded.progression_max,
                progression_step = excluded.progression_step",
            params![
                ex.id,
                ex.schedule_id,
                ex.name,
                ex.sort_order,
                metric,
                ex.target_sets,
                ex.target_value,
                ex.rest_seconds,
                i32::from(ex.progression_enabled),
                ex.progression_start,
                ex.progression_max,
                ex.progression_step,
            ],
        )?;
        Ok(())
    }

    pub fn list_workout_exercises_for_schedule(
        &self,
        schedule_id: &str,
    ) -> CoreResult<Vec<WorkoutExercise>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, name, sort_order, metric, target_sets, target_value,
                    rest_seconds, progression_enabled, progression_start, progression_max,
                    progression_step
             FROM workout_exercises
             WHERE schedule_id = ?1
             ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map(params![schedule_id], row_to_workout_exercise)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn list_all_workout_exercises(&self) -> CoreResult<Vec<WorkoutExercise>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, schedule_id, name, sort_order, metric, target_sets, target_value,
                    rest_seconds, progression_enabled, progression_start, progression_max,
                    progression_step
             FROM workout_exercises
             ORDER BY schedule_id ASC, sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], row_to_workout_exercise)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r??);
        }
        Ok(out)
    }

    pub fn delete_workout_exercise(&self, exercise_id: &str) -> CoreResult<()> {
        self.conn.execute(
            "DELETE FROM workout_exercises WHERE id = ?1",
            params![exercise_id],
        )?;
        Ok(())
    }

    pub fn upsert_workout_set_log(&self, log: &WorkoutSetLog) -> CoreResult<()> {
        self.conn.execute(
            "INSERT INTO workout_set_logs (
                id, occurrence_id, schedule_id, exercise_id, set_number,
                actual_value, target_value, recorded_at_utc
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(occurrence_id, exercise_id, set_number) DO UPDATE SET
                actual_value = excluded.actual_value,
                target_value = excluded.target_value,
                recorded_at_utc = excluded.recorded_at_utc",
            params![
                log.id,
                log.occurrence_id,
                log.schedule_id,
                log.exercise_id,
                log.set_number,
                log.actual_value,
                log.target_value,
                log.recorded_at_utc,
            ],
        )?;
        Ok(())
    }

    pub fn list_workout_set_logs_for_occurrence(
        &self,
        occurrence_id: &str,
    ) -> CoreResult<Vec<WorkoutSetLog>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, occurrence_id, schedule_id, exercise_id, set_number,
                    actual_value, target_value, recorded_at_utc
             FROM workout_set_logs
             WHERE occurrence_id = ?1
             ORDER BY exercise_id ASC, set_number ASC",
        )?;
        let rows = stmt.query_map(params![occurrence_id], row_to_workout_set_log)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_last_session_logs_for_exercise(
        &self,
        exercise_id: &str,
        exclude_occurrence_id: &str,
    ) -> CoreResult<Vec<WorkoutSetLog>> {
        let prev_occ_id: Option<String> = self
            .conn
            .query_row(
                "SELECT l.occurrence_id
                 FROM workout_set_logs l
                 JOIN occurrences o ON o.id = l.occurrence_id
                 WHERE l.exercise_id = ?1 AND l.occurrence_id != ?2
                 ORDER BY o.start_utc DESC, l.recorded_at_utc DESC
                 LIMIT 1",
                params![exercise_id, exclude_occurrence_id],
                |row| row.get(0),
            )
            .optional()?;

        let Some(occ_id) = prev_occ_id else {
            return Ok(Vec::new());
        };

        let mut stmt = self.conn.prepare(
            "SELECT id, occurrence_id, schedule_id, exercise_id, set_number,
                    actual_value, target_value, recorded_at_utc
             FROM workout_set_logs
             WHERE occurrence_id = ?1 AND exercise_id = ?2
             ORDER BY set_number ASC",
        )?;
        let rows = stmt.query_map(params![occ_id, exercise_id], row_to_workout_set_log)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn list_all_workout_set_logs(&self) -> CoreResult<Vec<WorkoutSetLog>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, occurrence_id, schedule_id, exercise_id, set_number,
                    actual_value, target_value, recorded_at_utc
             FROM workout_set_logs
             ORDER BY recorded_at_utc ASC, set_number ASC",
        )?;
        let rows = stmt.query_map([], row_to_workout_set_log)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn save_active_rest_timer(&self, timer: &ActiveRestTimer) -> CoreResult<()> {
        self.conn.execute(
            "INSERT INTO active_rest_timer (
                id, occurrence_id, exercise_id, exercise_name, set_number,
                duration_seconds, end_epoch_ms
            ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                occurrence_id = excluded.occurrence_id,
                exercise_id = excluded.exercise_id,
                exercise_name = excluded.exercise_name,
                set_number = excluded.set_number,
                duration_seconds = excluded.duration_seconds,
                end_epoch_ms = excluded.end_epoch_ms",
            params![
                timer.occurrence_id,
                timer.exercise_id,
                timer.exercise_name,
                timer.set_number,
                timer.duration_seconds,
                timer.end_epoch_ms,
            ],
        )?;
        Ok(())
    }

    pub fn get_active_rest_timer(&self) -> CoreResult<Option<ActiveRestTimer>> {
        self.conn
            .query_row(
                "SELECT occurrence_id, exercise_id, exercise_name, set_number,
                        duration_seconds, end_epoch_ms
                 FROM active_rest_timer WHERE id = 1",
                [],
                |row| {
                    Ok(ActiveRestTimer {
                        occurrence_id: row.get(0)?,
                        exercise_id: row.get(1)?,
                        exercise_name: row.get(2)?,
                        set_number: row.get(3)?,
                        duration_seconds: row.get(4)?,
                        end_epoch_ms: row.get(5)?,
                    })
                },
            )
            .optional()
            .map_err(CoreError::from)
    }

    pub fn clear_active_rest_timer(&self) -> CoreResult<()> {
        self.conn
            .execute("DELETE FROM active_rest_timer WHERE id = 1", [])?;
        Ok(())
    }
}

fn row_to_schedule(row: &rusqlite::Row<'_>) -> rusqlite::Result<CoreResult<Schedule>> {
    let target_json: String = row.get(6)?;
    let rule_json: String = row.get(7)?;
    let reminders_json: String = row.get(8)?;
    let priority_json: String = row.get(12)?;
    let status_json: String = row.get(13)?;

    let parsed = (|| -> CoreResult<Schedule> {
        let target: TargetSpec = serde_json::from_str(&target_json)?;
        let rule: RecurrenceRule = serde_json::from_str(&rule_json)?;
        let reminders = serde_json::from_str(&reminders_json)?;
        let priority: Priority = serde_json::from_str(&priority_json)?;
        let status: ScheduleStatus = serde_json::from_str(&status_json)?;
        Ok(Schedule {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            category: row.get(3)?,
            icon: row.get(4)?,
            color_hex: row.get(5)?,
            target,
            rule,
            reminders,
            start_date: row.get(9)?,
            end_date: row.get(10)?,
            end_after_count: row.get(11)?,
            priority,
            status,
            chain_next_schedule_id: row.get(14)?,
            rule_version: row.get(15)?,
            created_at_utc: row.get(16)?,
            updated_at_utc: row.get(17)?,
        })
    })();
    Ok(parsed)
}

fn row_to_occurrence(row: &rusqlite::Row<'_>) -> rusqlite::Result<CoreResult<Occurrence>> {
    let status_json: String = row.get(6)?;
    let parsed = (|| -> CoreResult<Occurrence> {
        let status: OccurrenceStatus = serde_json::from_str(&status_json)?;
        Ok(Occurrence {
            id: row.get(0)?,
            schedule_id: row.get(1)?,
            rule_version: row.get(2)?,
            start_utc: row.get(3)?,
            end_utc: row.get(4)?,
            logical_date: row.get(5)?,
            status,
            recorded_value: row.get(7)?,
            note: row.get(8)?,
            rescheduled_from_utc: row.get(9)?,
            is_skipped_reason: row.get(10)?,
            completed_at_utc: row.get(11)?,
        })
    })();
    Ok(parsed)
}

fn row_to_workout_exercise(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<CoreResult<WorkoutExercise>> {
    let metric_json: String = row.get(4)?;
    let prog_enabled: i32 = row.get(8)?;
    let parsed = (|| -> CoreResult<WorkoutExercise> {
        let metric: ExerciseMetric = serde_json::from_str(&metric_json)?;
        Ok(WorkoutExercise {
            id: row.get(0)?,
            schedule_id: row.get(1)?,
            name: row.get(2)?,
            sort_order: row.get(3)?,
            metric,
            target_sets: row.get(5)?,
            target_value: row.get(6)?,
            rest_seconds: row.get(7)?,
            progression_enabled: prog_enabled != 0,
            progression_start: row.get(9)?,
            progression_max: row.get(10)?,
            progression_step: row.get(11)?,
        })
    })();
    Ok(parsed)
}

fn row_to_workout_set_log(row: &rusqlite::Row<'_>) -> rusqlite::Result<WorkoutSetLog> {
    Ok(WorkoutSetLog {
        id: row.get(0)?,
        occurrence_id: row.get(1)?,
        schedule_id: row.get(2)?,
        exercise_id: row.get(3)?,
        set_number: row.get(4)?,
        actual_value: row.get(5)?,
        target_value: row.get(6)?,
        recorded_at_utc: row.get(7)?,
    })
}
