use std::collections::HashMap;

use crate::models::{
    ActiveRestTimer, ExerciseMetric, WorkoutExercise, WorkoutExerciseState, WorkoutSessionState,
    WorkoutSetLog, WorkoutSetState,
};

pub fn format_last_session_label(metric: ExerciseMetric, value: u32) -> String {
    match metric {
        ExerciseMetric::Reps => {
            if value == 1 {
                "Last: 1 rep".to_string()
            } else {
                format!("Last: {value} reps")
            }
        }
        ExerciseMetric::HoldSeconds => format!("Last: {value}s hold"),
    }
}

/// Computes the suggested target value and human-readable explanation for an exercise
/// based on the most recent previous session's logs.
///
/// The returned value is always a suggestion — the user can override it before recording.
pub fn compute_suggested_target(
    exercise: &WorkoutExercise,
    last_session_logs: &[WorkoutSetLog],
) -> (u32, String) {
    let base_target = if exercise.progression_enabled && exercise.progression_start > 0 {
        clamp_max(exercise.progression_start, exercise.progression_max)
    } else {
        exercise.target_value.max(1)
    };

    if last_session_logs.is_empty() {
        let reason = if exercise.progression_enabled && exercise.progression_start > 0 {
            "Starting target from progression rule".to_string()
        } else {
            "Base target".to_string()
        };
        return (base_target, reason);
    }

    let last_by_set: HashMap<u32, &WorkoutSetLog> = last_session_logs
        .iter()
        .map(|l| (l.set_number, l))
        .collect();

    let last_target = last_session_logs
        .first()
        .map(|l| l.target_value)
        .filter(|&v| v > 0)
        .unwrap_or(base_target);

    if !exercise.progression_enabled {
        return (last_target, "Manual target".to_string());
    }

    let required_sets = exercise.target_sets.max(1);
    let mut all_sets_hit = true;
    for set_num in 1..=required_sets {
        match last_by_set.get(&set_num) {
            Some(log) => {
                let threshold = if log.target_value > 0 {
                    log.target_value
                } else {
                    last_target
                };
                if log.actual_value < threshold {
                    all_sets_hit = false;
                    break;
                }
            }
            None => {
                all_sets_hit = false;
                break;
            }
        }
    }

    if all_sets_hit {
        let step = exercise.progression_step.max(1);
        let next = clamp_max(last_target.saturating_add(step), exercise.progression_max);
        if next > last_target {
            (
                next,
                format!("Suggested +{step} after hitting all sets last session"),
            )
        } else {
            (last_target, "Reached configured max target".to_string())
        }
    } else {
        (
            last_target,
            "Keep target until all sets are hit".to_string(),
        )
    }
}

fn clamp_max(value: u32, max_value: u32) -> u32 {
    if max_value > 0 {
        value.min(max_value)
    } else {
        value
    }
}

pub fn build_session_state(
    occurrence_id: &str,
    schedule_id: &str,
    exercises: &[WorkoutExercise],
    current_logs: &[WorkoutSetLog],
    last_logs_by_exercise: &HashMap<String, Vec<WorkoutSetLog>>,
    active_rest: Option<ActiveRestTimer>,
) -> WorkoutSessionState {
    let mut total_sets: u32 = 0;
    let mut recorded_sets: u32 = 0;
    let mut exercise_states = Vec::with_capacity(exercises.len());

    for ex in exercises {
        let empty = Vec::new();
        let last_logs = last_logs_by_exercise.get(&ex.id).unwrap_or(&empty);
        let (suggested_target, progression_reason) = compute_suggested_target(ex, last_logs);

        let last_by_set: HashMap<u32, &WorkoutSetLog> =
            last_logs.iter().map(|l| (l.set_number, l)).collect();
        let cur_by_set: HashMap<u32, &WorkoutSetLog> = current_logs
            .iter()
            .filter(|l| l.exercise_id == ex.id)
            .map(|l| (l.set_number, l))
            .collect();

        let target_sets = ex.target_sets.max(1);
        let mut sets = Vec::with_capacity(target_sets as usize);
        for set_num in 1..=target_sets {
            total_sets = total_sets.saturating_add(1);
            let cur = cur_by_set.get(&set_num);
            if cur.is_some() {
                recorded_sets = recorded_sets.saturating_add(1);
            }
            let last_val = last_by_set.get(&set_num).map(|l| l.actual_value);
            let last_label = last_val.map(|v| format_last_session_label(ex.metric, v));
            let set_target = cur
                .map(|l| l.target_value)
                .filter(|&v| v > 0)
                .unwrap_or(suggested_target);

            sets.push(WorkoutSetState {
                set_number: set_num,
                target_value: set_target,
                actual_value: cur.map(|l| l.actual_value),
                last_session_value: last_val,
                last_session_label: last_label,
            });
        }

        exercise_states.push(WorkoutExerciseState {
            exercise: ex.clone(),
            suggested_target,
            progression_reason,
            sets,
        });
    }

    let is_complete = total_sets > 0 && recorded_sets >= total_sets;
    WorkoutSessionState {
        occurrence_id: occurrence_id.to_string(),
        schedule_id: schedule_id.to_string(),
        exercises: exercise_states,
        total_sets,
        recorded_sets,
        is_complete,
        active_rest,
    }
}

/// Calculates remaining seconds for a timestamp-based rest timer using ceiling rounding.
pub fn compute_rest_remaining_seconds(end_epoch_ms: i64, now_epoch_ms: i64) -> u32 {
    let diff = end_epoch_ms.saturating_sub(now_epoch_ms);
    if diff <= 0 {
        return 0;
    }
    let secs = (diff + 999) / 1000;
    u32::try_from(secs).unwrap_or(u32::MAX)
}
