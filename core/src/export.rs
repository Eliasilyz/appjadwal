use std::collections::HashSet;

use crate::error::{CoreError, CoreResult};
use crate::models::{BackupBundle, BackupPreview, LogEntry, Occurrence, Schedule};
use crate::schedule_engine::{parse_date, validate_rule};

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub fn bundle_to_json(bundle: &BackupBundle) -> CoreResult<String> {
    Ok(serde_json::to_string_pretty(bundle)?)
}

pub fn json_to_bundle(json: &str) -> CoreResult<BackupBundle> {
    Ok(serde_json::from_str(json)?)
}

pub fn validate_backup_bundle(
    bundle: &BackupBundle,
    max_schema_version: u32,
) -> CoreResult<BackupPreview> {
    if bundle.schema_version == 0 || bundle.schema_version > max_schema_version {
        return Err(CoreError::InvalidInput {
            detail: format!(
                "Unsupported backup schema v{} (supported: 1..={max_schema_version}).",
                bundle.schema_version
            ),
        });
    }
    if bundle.settings.day_start_hour > 12 {
        return Err(CoreError::InvalidInput {
            detail: "Invalid backup settings: day start hour must be between 0 and 12.".to_string(),
        });
    }

    let mut schedule_ids = HashSet::with_capacity(bundle.schedules.len());
    for s in &bundle.schedules {
        if s.id.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: "Invalid backup: schedule ID cannot be empty.".to_string(),
            });
        }
        if s.name.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: format!("Invalid backup: schedule '{}' has an empty name.", s.id),
            });
        }
        if !schedule_ids.insert(s.id.as_str()) {
            return Err(CoreError::InvalidInput {
                detail: format!("Invalid backup: duplicate schedule ID '{}'.", s.id),
            });
        }
        validate_rule(&s.rule)?;
        let _ = parse_date(&s.start_date)?;
    }

    let mut occurrence_ids = HashSet::with_capacity(bundle.occurrences.len());
    for o in &bundle.occurrences {
        if o.id.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: "Invalid backup: occurrence ID cannot be empty.".to_string(),
            });
        }
        if !schedule_ids.contains(o.schedule_id.as_str()) {
            return Err(CoreError::InvalidInput {
                detail: format!(
                    "Invalid backup: occurrence '{}' references unknown schedule '{}'.",
                    o.id, o.schedule_id
                ),
            });
        }
        if !occurrence_ids.insert(o.id.as_str()) {
            return Err(CoreError::InvalidInput {
                detail: format!("Invalid backup: duplicate occurrence ID '{}'.", o.id),
            });
        }
    }

    for l in &bundle.logs {
        if !schedule_ids.contains(l.schedule_id.as_str()) {
            return Err(CoreError::InvalidInput {
                detail: format!(
                    "Invalid backup: log '{}' references unknown schedule '{}'.",
                    l.id, l.schedule_id
                ),
            });
        }
    }

    let mut exercise_ids = HashSet::with_capacity(bundle.workout_exercises.len());
    for we in &bundle.workout_exercises {
        if we.id.trim().is_empty() {
            return Err(CoreError::InvalidInput {
                detail: "Invalid backup: workout exercise ID cannot be empty.".to_string(),
            });
        }
        if !schedule_ids.contains(we.schedule_id.as_str()) {
            return Err(CoreError::InvalidInput {
                detail: format!(
                    "Invalid backup: exercise '{}' references unknown schedule '{}'.",
                    we.id, we.schedule_id
                ),
            });
        }
        exercise_ids.insert(we.id.as_str());
    }

    for wl in &bundle.workout_set_logs {
        if !schedule_ids.contains(wl.schedule_id.as_str())
            || !occurrence_ids.contains(wl.occurrence_id.as_str())
            || !exercise_ids.contains(wl.exercise_id.as_str())
        {
            return Err(CoreError::InvalidInput {
                detail: format!(
                    "Invalid backup: workout set log '{}' has broken references.",
                    wl.id
                ),
            });
        }
    }

    Ok(BackupPreview {
        schema_version: bundle.schema_version,
        exported_at_utc: bundle.exported_at_utc.clone(),
        schedule_count: u32::try_from(bundle.schedules.len()).unwrap_or(u32::MAX),
        occurrence_count: u32::try_from(bundle.occurrences.len()).unwrap_or(u32::MAX),
        log_count: u32::try_from(bundle.logs.len()).unwrap_or(u32::MAX),
        workout_exercise_count: u32::try_from(bundle.workout_exercises.len()).unwrap_or(u32::MAX),
        workout_set_log_count: u32::try_from(bundle.workout_set_logs.len()).unwrap_or(u32::MAX),
    })
}

pub fn logs_to_csv(
    schedules: &[Schedule],
    occurrences: &[Occurrence],
    logs: &[LogEntry],
) -> String {
    let mut out = String::from(
        "record_type,id,schedule_id,schedule_name,timestamp_utc,logical_date,status,value,note\n",
    );

    let name_map: std::collections::HashMap<&str, &str> = schedules
        .iter()
        .map(|s| (s.id.as_str(), s.name.as_str()))
        .collect();

    for occ in occurrences {
        let s_name = name_map
            .get(occ.schedule_id.as_str())
            .copied()
            .unwrap_or("");
        let val = occ
            .recorded_value
            .map(|v| format!("{v}"))
            .unwrap_or_default();
        out.push_str(&format!(
            "occurrence,{},{},{},{},{},{:?},{},{}\n",
            csv_escape(&occ.id),
            csv_escape(&occ.schedule_id),
            csv_escape(s_name),
            csv_escape(&occ.start_utc),
            csv_escape(&occ.logical_date),
            occ.status,
            csv_escape(&val),
            csv_escape(&occ.note),
        ));
    }

    for log in logs {
        let s_name = name_map
            .get(log.schedule_id.as_str())
            .copied()
            .unwrap_or("");
        let val = log.value.map(|v| format!("{v}")).unwrap_or_default();
        out.push_str(&format!(
            "log,{},{},{},{},,{:?},{},{}\n",
            csv_escape(&log.id),
            csv_escape(&log.schedule_id),
            csv_escape(s_name),
            csv_escape(&log.timestamp_utc),
            log.status,
            csv_escape(&val),
            csv_escape(&log.note),
        ));
    }

    out
}
