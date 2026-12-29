package com.cadence.habits.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.ExerciseMetric
import com.cadence.habits.core.Schedule
import com.cadence.habits.core.ScheduleStatus
import com.cadence.habits.core.StreakInfo
import com.cadence.habits.core.WorkoutExercise

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ScheduleDetailScreen(
    repository: CoreRepository,
    scheduleId: String,
    onBack: () -> Unit,
    onEdit: () -> Unit
) {
    var schedule by remember { mutableStateOf<Schedule?>(null) }
    var streak by remember { mutableStateOf<StreakInfo?>(null) }
    var exercises by remember { mutableStateOf<List<WorkoutExercise>>(emptyList()) }
    var showAddExercise by remember { mutableStateOf(false) }

    fun load() {
        schedule = repository.getSchedule(scheduleId).getOrNull()
        streak = repository.getStreak(scheduleId).getOrNull()
        exercises = repository.listWorkoutExercises(scheduleId).getOrElse { emptyList() }
    }

    LaunchedEffect(scheduleId) { load() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(schedule?.name ?: stringResource(R.string.nav_detail)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.action_back)
                        )
                    }
                },
                actions = {
                    IconButton(onClick = onEdit) {
                        Icon(Icons.Default.Edit, contentDescription = stringResource(R.string.nav_edit))
                    }
                }
            )
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            schedule?.let { s ->
                Text(
                    text = "${s.category} • ${stringResource(R.string.detail_start_date, s.startDate)}",
                    style = MaterialTheme.typography.labelLarge,
                    color = MaterialTheme.colorScheme.primary
                )
                if (s.description.isNotBlank()) {
                    Card(modifier = Modifier.fillMaxWidth()) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Text(
                                text = stringResource(R.string.detail_description_title),
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                            Text(
                                text = s.description,
                                style = MaterialTheme.typography.bodyMedium
                            )
                        }
                    }
                }
                Text(
                    text = stringResource(R.string.detail_rule_version, s.ruleVersion.toInt()),
                    style = MaterialTheme.typography.labelMedium
                )
            }

            streak?.let { st ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    MetricCard(
                        stringResource(R.string.detail_current_streak),
                        st.currentStreak.toString(),
                        Modifier.weight(1f)
                    )
                    MetricCard(
                        stringResource(R.string.detail_best_streak),
                        st.bestStreak.toString(),
                        Modifier.weight(1f)
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    MetricCard(
                        stringResource(R.string.detail_freezes),
                        "${st.freezesAvailable}/2",
                        Modifier.weight(1f)
                    )
                    MetricCard(
                        stringResource(R.string.detail_consistency),
                        "${st.consistencyScore}",
                        Modifier.weight(1f)
                    )
                }
                Card(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text("${stringResource(R.string.detail_completed)}: ${st.totalCompleted}")
                        Text("${stringResource(R.string.detail_missed)}: ${st.totalMissed}")
                        Text("${stringResource(R.string.detail_skipped)}: ${st.totalSkipped}")
                    }
                }
                st.lastFreezeUsedDate?.let { date ->
                    Text(
                        text = stringResource(R.string.detail_freeze_used, date),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                }
            }

            // Exercises section (for workout schedules)
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = stringResource(R.string.workout_exercises_title),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                OutlinedButton(onClick = { showAddExercise = true }) {
                    Icon(Icons.Default.Add, contentDescription = null)
                    Text(stringResource(R.string.workout_add_exercise))
                }
            }

            if (exercises.isEmpty()) {
                Text(
                    text = stringResource(R.string.workout_no_exercises),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            } else {
                exercises.forEach { ex ->
                    Card(modifier = Modifier.fillMaxWidth()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = ex.name,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold
                                )
                                val summary = if (ex.metric == ExerciseMetric.HOLD_SECONDS) {
                                    stringResource(
                                        R.string.workout_summary_hold,
                                        ex.targetSets.toInt(),
                                        ex.targetValue.toInt(),
                                        ex.restSeconds.toInt()
                                    )
                                } else {
                                    stringResource(
                                        R.string.workout_summary_reps,
                                        ex.targetSets.toInt(),
                                        ex.targetValue.toInt(),
                                        ex.restSeconds.toInt()
                                    )
                                }
                                Text(
                                    text = summary,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                                if (ex.progressionEnabled) {
                                    Text(
                                        text = stringResource(
                                            R.string.workout_progression_badge,
                                            ex.progressionStart.toInt(),
                                            ex.progressionMax.toInt(),
                                            ex.progressionStep.toInt()
                                        ),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.primary
                                    )
                                }
                            }
                            IconButton(
                                onClick = {
                                    repository.deleteWorkoutExercise(ex.id)
                                    load()
                                }
                            ) {
                                Icon(
                                    Icons.Default.Delete,
                                    contentDescription = stringResource(R.string.workout_delete_exercise),
                                    tint = MaterialTheme.colorScheme.error
                                )
                            }
                        }
                    }
                }
            }

            Spacer(modifier = Modifier.height(4.dp))

            schedule?.let { s ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = {
                        val next = if (s.status == ScheduleStatus.PAUSED) {
                            ScheduleStatus.ACTIVE
                        } else {
                            ScheduleStatus.PAUSED
                        }
                        repository.setScheduleStatus(s.id, next)
                        load()
                    }) {
                        Text(
                            stringResource(
                                if (s.status == ScheduleStatus.PAUSED) R.string.action_resume
                                else R.string.action_pause
                            )
                        )
                    }
                    OutlinedButton(
                        onClick = {
                            repository.deleteSchedule(s.id)
                            onBack()
                        },
                        colors = ButtonDefaults.outlinedButtonColors(
                            contentColor = MaterialTheme.colorScheme.error
                        )
                    ) {
                        Text(stringResource(R.string.action_delete))
                    }
                }
            }
        }
    }

    if (showAddExercise) {
        AddExerciseDialog(
            scheduleId = scheduleId,
            nextOrder = exercises.size.toUInt(),
            onDismiss = { showAddExercise = false },
            onSave = { ex ->
                repository.saveWorkoutExercise(ex)
                showAddExercise = false
                load()
            }
        )
    }
}

@Composable
private fun AddExerciseDialog(
    scheduleId: String,
    nextOrder: UInt,
    onDismiss: () -> Unit,
    onSave: (WorkoutExercise) -> Unit
) {
    var name by remember { mutableStateOf("") }
    var metric by remember { mutableStateOf(ExerciseMetric.REPS) }
    var setsText by remember { mutableStateOf("3") }
    var targetText by remember { mutableStateOf("6") }
    var restText by remember { mutableStateOf("60") }
    var progEnabled by remember { mutableStateOf(true) }
    var progStartText by remember { mutableStateOf("6") }
    var progMaxText by remember { mutableStateOf("12") }
    var progStepText by remember { mutableStateOf("1") }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.workout_add_exercise)) },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(stringResource(R.string.workout_exercise_name)) },
                    placeholder = { Text(stringResource(R.string.workout_exercise_name_hint)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(
                        selected = metric == ExerciseMetric.REPS,
                        onClick = { metric = ExerciseMetric.REPS },
                        label = { Text(stringResource(R.string.workout_metric_reps)) }
                    )
                    FilterChip(
                        selected = metric == ExerciseMetric.HOLD_SECONDS,
                        onClick = { metric = ExerciseMetric.HOLD_SECONDS },
                        label = { Text(stringResource(R.string.workout_metric_hold)) }
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = setsText,
                        onValueChange = { setsText = it.filter(Char::isDigit) },
                        label = { Text(stringResource(R.string.workout_target_sets)) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedTextField(
                        value = targetText,
                        onValueChange = { targetText = it.filter(Char::isDigit) },
                        label = {
                            Text(
                                stringResource(
                                    if (metric == ExerciseMetric.HOLD_SECONDS) {
                                        R.string.workout_target_value_hold
                                    } else {
                                        R.string.workout_target_value_reps
                                    }
                                )
                            )
                        },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f)
                    )
                }
                OutlinedTextField(
                    value = restText,
                    onValueChange = { restText = it.filter(Char::isDigit) },
                    label = { Text(stringResource(R.string.workout_rest_seconds)) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.fillMaxWidth()
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        stringResource(R.string.workout_progression_enable),
                        style = MaterialTheme.typography.bodySmall,
                        modifier = Modifier.weight(1f)
                    )
                    Switch(checked = progEnabled, onCheckedChange = { progEnabled = it })
                }
                if (progEnabled) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = progStartText,
                            onValueChange = { progStartText = it.filter(Char::isDigit) },
                            label = { Text(stringResource(R.string.workout_progression_start)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f)
                        )
                        OutlinedTextField(
                            value = progMaxText,
                            onValueChange = { progMaxText = it.filter(Char::isDigit) },
                            label = { Text(stringResource(R.string.workout_progression_max)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f)
                        )
                        OutlinedTextField(
                            value = progStepText,
                            onValueChange = { progStepText = it.filter(Char::isDigit) },
                            label = { Text(stringResource(R.string.workout_progression_step)) },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f)
                        )
                    }
                }
            }
        },
        confirmButton = {
            Button(
                enabled = name.isNotBlank(),
                onClick = {
                    val target = (targetText.toUIntOrNull() ?: 6u).coerceAtLeast(1u)
                    val start = (progStartText.toUIntOrNull() ?: target).coerceAtLeast(1u)
                    onSave(
                        WorkoutExercise(
                            id = "",
                            scheduleId = scheduleId,
                            name = name.trim(),
                            sortOrder = nextOrder,
                            metric = metric,
                            targetSets = (setsText.toUIntOrNull() ?: 3u).coerceAtLeast(1u),
                            targetValue = target,
                            restSeconds = (restText.toUIntOrNull() ?: 60u).coerceAtLeast(1u),
                            progressionEnabled = progEnabled,
                            progressionStart = start,
                            progressionMax = progMaxText.toUIntOrNull() ?: 0u,
                            progressionStep = (progStepText.toUIntOrNull() ?: 1u).coerceAtLeast(1u)
                        )
                    )
                }
            ) {
                Text(stringResource(R.string.action_save))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.action_cancel))
            }
        }
    )
}

@Composable
private fun MetricCard(label: String, value: String, modifier: Modifier = Modifier) {
    Card(modifier = modifier) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(
                label,
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Text(value, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
        }
    }
}
