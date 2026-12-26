use crate::error::CoreResult;
use crate::models::{BackupBundle, LogEntry, Occurrence, Schedule};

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
