package com.cadence.habits.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Timer
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.ActiveRestTimer
import com.cadence.habits.core.ExerciseMetric
import com.cadence.habits.core.WorkoutExerciseState
import com.cadence.habits.core.WorkoutSessionState
import kotlinx.coroutines.delay

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun WorkoutSessionScreen(
    repository: CoreRepository,
    occurrenceId: String,
    scheduleId: String,
    onBack: () -> Unit
) {
    val context = LocalContext.current
    var scheduleName by remember { mutableStateOf("") }
    var session by remember { mutableStateOf<WorkoutSessionState?>(null) }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var completedBanner by remember { mutableStateOf(false) }

    // Per-exercise editable target override (seeded from Rust suggestedTarget).
    val targetOverrides = remember { mutableStateMapOf<String, String>() }
    // Per-(exerciseId:setNumber) editable actual input.
    val actualInputs = remember { mutableStateMapOf<String, String>() }

    // Display clock sampled from system time; countdown is always computed from endEpochMs.
    var nowMs by remember { mutableLongStateOf(System.currentTimeMillis()) }

    fun seedInputs(state: WorkoutSessionState) {
        state.exercises.forEach { exState ->
            val exId = exState.exercise.id
            if (!targetOverrides.containsKey(exId)) {
                targetOverrides[exId] = exState.suggestedTarget.toString()
            }
            exState.sets.forEach { set ->
                val key = "$exId:${set.setNumber}"
                if (!actualInputs.containsKey(key)) {
                    actualInputs[key] = (set.actualValue ?: set.targetValue).toString()
                }
            }
        }
    }

    fun load() {
        scheduleName = repository.getSchedule(scheduleId).getOrNull()?.name ?: ""
        repository.getWorkoutSession(occurrenceId)
            .onSuccess { state ->
                session = state
                completedBanner = state.isComplete
                seedInputs(state)
                errorMessage = null
            }
            .onFailure { errorMessage = it.message }
    }

    LaunchedEffect(occurrenceId) { load() }

    val activeRest = session?.activeRest
    LaunchedEffect(activeRest?.endEpochMs) {
        val targetEnd = activeRest?.endEpochMs ?: return@LaunchedEffect
        while (true) {
            val current = System.currentTimeMillis()
            nowMs = current
            if (current >= targetEnd) {
                load()
                break
            }
            delay(250L)
        }
    }

    fun formatMmSs(totalSeconds: Int): String {
        val clamped = totalSeconds.coerceAtLeast(0)
        val m = clamped / 60
        val s = clamped % 60
        return "%d:%02d".format(m, s)
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(scheduleName.ifBlank { stringResource(R.string.workout_title) })
                },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.action_back)
                        )
                    }
                }
            )
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp)
        ) {
            session?.let { state ->
                val progress = if (state.totalSets == 0u) 0f else state.recordedSets.toFloat() / state.totalSets.toFloat()
                Text(
                    text = stringResource(
                        R.string.workout_sets_progress,
                        state.recordedSets.toInt(),
                        state.totalSets.toInt()
                    ),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                Spacer(modifier = Modifier.height(6.dp))
                LinearProgressIndicator(
                    progress = { progress },
                    modifier = Modifier.fillMaxWidth(),
                    gapSize = 0.dp,
                    drawStopIndicator = {}
                )
                Spacer(modifier = Modifier.height(10.dp))

                if (completedBanner) {
                    Card(
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer),
                        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            modifier = Modifier.padding(12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Icon(
                                Icons.Default.CheckCircle,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onPrimaryContainer
                            )
                            Text(
                                text = stringResource(R.string.workout_session_completed),
                                color = MaterialTheme.colorScheme.onPrimaryContainer,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.Medium
                            )
                        }
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }

                state.activeRest?.let { timer ->
                    val remaining = repository.restRemainingSeconds(timer.endEpochMs, nowMs).toInt()
                    if (remaining > 0) {
                        RestTimerCard(
                            timer = timer,
                            formattedRemaining = formatMmSs(remaining),
                            onAdjust = { delta ->
                                repository.adjustRestTimer(delta)
                                    .onSuccess { updated ->
                                        nowMs = System.currentTimeMillis()
                                        if (updated != null) {
                                            AlarmScheduler.scheduleRestTimer(context, updated, scheduleId)
                                        } else {
                                            AlarmScheduler.cancelRestTimer(context)
                                        }
                                        load()
                                    }
                                    .onFailure { errorMessage = it.message }
                            },
                            onSkip = {
                                repository.skipRestTimer()
                                    .onSuccess {
                                        AlarmScheduler.cancelRestTimer(context)
                                        load()
                                    }
                                    .onFailure { errorMessage = it.message }
                            }
                        )
                        Spacer(modifier = Modifier.height(10.dp))
                    }
                }

                errorMessage?.let { msg ->
                    Text(
                        msg,
                        color = MaterialTheme.colorScheme.error,
                        style = MaterialTheme.typography.bodySmall
                    )
                    Spacer(modifier = Modifier.height(8.dp))
                }

                if (state.exercises.isEmpty()) {
                    Column(
                        modifier = Modifier.fillMaxSize(),
                        verticalArrangement = Arrangement.Center,
                        horizontalAlignment = Alignment.CenterHorizontally
                    ) {
                        Text(
                            text = stringResource(R.string.workout_no_exercises),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                } else {
                    LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        items(state.exercises, key = { it.exercise.id }) { exState ->
                            ExerciseSessionCard(
                                state = exState,
                                targetOverrideText = targetOverrides[exState.exercise.id]
                                    ?: exState.suggestedTarget.toString(),
                                onTargetOverrideChange = { value ->
                                    targetOverrides[exState.exercise.id] = value.filter(Char::isDigit)
                                },
                                actualInputFor = { setNumber ->
                                    val key = "${exState.exercise.id}:$setNumber"
                                    actualInputs[key] ?: exState.suggestedTarget.toString()
                                },
                                onActualInputChange = { setNumber, value ->
                                    actualInputs["${exState.exercise.id}:$setNumber"] =
                                        value.filter(Char::isDigit)
                                },
                                onLogSet = { setNumber ->
                                    val exId = exState.exercise.id
                                    val key = "$exId:$setNumber"
                                    val overrideTarget = (targetOverrides[exId]?.toUIntOrNull()
                                        ?: exState.suggestedTarget).coerceAtLeast(1u)
                                    val actualVal = actualInputs[key]?.toUIntOrNull()
                                        ?: overrideTarget
                                    repository.recordWorkoutSet(
                                        occurrenceId = occurrenceId,
                                        exerciseId = exId,
                                        setNumber = setNumber,
                                        actualValue = actualVal,
                                        targetValue = overrideTarget
                                    ).onSuccess { result ->
                                        session = result.session
                                        completedBanner = result.session.isComplete
                                        nowMs = System.currentTimeMillis()
                                        val rest = result.restTimer
                                        if (rest != null) {
                                            AlarmScheduler.scheduleRestTimer(context, rest, scheduleId)
                                        } else {
                                            AlarmScheduler.cancelRestTimer(context)
                                        }
                                        if (result.sessionJustCompleted) {
                                            AlarmScheduler.rescheduleNearestAlarms(context, repository)
                                        }
                                        errorMessage = null
                                    }.onFailure { errorMessage = it.message }
                                }
                            )
                        }
                        item { Spacer(modifier = Modifier.height(24.dp)) }
                    }
                }
            }
        }
    }
}

@Composable
private fun RestTimerCard(
    timer: ActiveRestTimer,
    formattedRemaining: String,
    onAdjust: (Int) -> Unit,
    onSkip: () -> Unit
) {
    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        Icons.Default.Timer,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSecondaryContainer
                    )
                    Column {
                        Text(
                            text = stringResource(R.string.rest_timer_title),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.onSecondaryContainer
                        )
                        Text(
                            text = stringResource(
                                R.string.rest_timer_after_set,
                                timer.exerciseName,
                                timer.setNumber.toInt()
                            ),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSecondaryContainer
                        )
                    }
                }
                Text(
                    text = formattedRemaining,
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onSecondaryContainer
                )
            }
            Spacer(modifier = Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                OutlinedButton(
                    onClick = { onAdjust(-15) },
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.rest_timer_minus_15))
                }
                OutlinedButton(
                    onClick = { onAdjust(15) },
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.rest_timer_plus_15))
                }
                TextButton(
                    onClick = onSkip,
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.rest_timer_skip))
                }
            }
        }
    }
}

@Composable
private fun ExerciseSessionCard(
    state: WorkoutExerciseState,
    targetOverrideText: String,
    onTargetOverrideChange: (String) -> Unit,
    actualInputFor: (UInt) -> String,
    onActualInputChange: (UInt, String) -> Unit,
    onLogSet: (UInt) -> Unit
) {
    val unitLabel = if (state.exercise.metric == ExerciseMetric.HOLD_SECONDS) "s" else "reps"

    Card(
        modifier = Modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp)
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = state.exercise.name,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        text = stringResource(
                            R.string.workout_suggested_target,
                            state.suggestedTarget.toInt(),
                            unitLabel
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                    if (state.progressionReason.isNotBlank()) {
                        Text(
                            text = state.progressionReason,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
                OutlinedTextField(
                    value = targetOverrideText,
                    onValueChange = onTargetOverrideChange,
                    label = { Text(stringResource(R.string.workout_override_target)) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                    modifier = Modifier.width(92.dp)
                )
            }

            state.sets.forEach { set ->
                val isLogged = set.actualValue != null
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = stringResource(R.string.workout_set_label, set.setNumber.toInt()),
                            style = MaterialTheme.typography.bodyMedium,
                            fontWeight = if (isLogged) FontWeight.SemiBold else FontWeight.Normal
                        )
                        set.lastSessionLabel?.let { last ->
                            Text(
                                text = last,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                    OutlinedTextField(
                        value = actualInputFor(set.setNumber),
                        onValueChange = { onActualInputChange(set.setNumber, it) },
                        label = { Text(unitLabel) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.width(86.dp)
                    )
                    Button(onClick = { onLogSet(set.setNumber) }) {
                        Text(
                            stringResource(
                                if (isLogged) R.string.workout_set_update else R.string.workout_set_log
                            )
                        )
                    }
                }
            }
        }
    }
}
