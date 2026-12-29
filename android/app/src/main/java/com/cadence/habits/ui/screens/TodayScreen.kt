package com.cadence.habits.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.FitnessCenter
import androidx.compose.material.icons.filled.Timer
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.SwipeToDismissBox
import androidx.compose.material3.SwipeToDismissBoxValue
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberSwipeToDismissBoxState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.OccurrenceStatus
import com.cadence.habits.core.TargetSpec
import com.cadence.habits.core.TodayItem
import com.cadence.habits.ui.components.TimerDialog
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TodayScreen(
    repository: CoreRepository,
    onAddClick: () -> Unit,
    onItemClick: (String) -> Unit,
    onOpenWorkout: (String, String) -> Unit = { _, _ -> }
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }

    var items by remember { mutableStateOf<List<TodayItem>>(emptyList()) }
    var workoutScheduleIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var conflictCount by remember { mutableStateOf(0) }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var timerItem by remember { mutableStateOf<TodayItem?>(null) }

    fun refresh() {
        repository.getTodayItems()
            .onSuccess { list ->
                items = list
                workoutScheduleIds = list
                    .map { it.occurrence.scheduleId }
                    .distinct()
                    .filter { sid ->
                        repository.listWorkoutExercises(sid).getOrElse { emptyList() }.isNotEmpty()
                    }
                    .toSet()
                errorMessage = null
            }
            .onFailure { errorMessage = it.message }
        conflictCount = repository.detectConflicts().getOrElse { emptyList() }.size
        AlarmScheduler.rescheduleNearestAlarms(context, repository)
    }

    LaunchedEffect(Unit) { refresh() }

    fun markStatus(item: TodayItem, status: OccurrenceStatus, label: String, showUndoSnackbar: Boolean = true) {
        val prevStatus = item.occurrence.status
        repository.recordOccurrence(item.occurrence.id, status)
            .onSuccess {
                refresh()
                if (showUndoSnackbar) {
                    scope.launch {
                        val res = snackbarHostState.showSnackbar(
                            message = label,
                            actionLabel = context.getString(R.string.action_undo),
                            duration = SnackbarDuration.Short
                        )
                        if (res == SnackbarResult.ActionPerformed) {
                            repository.recordOccurrence(item.occurrence.id, prevStatus)
                            refresh()
                        }
                    }
                }
            }
            .onFailure { errorMessage = it.message }
    }

    val completedCount = items.count { it.occurrence.status == OccurrenceStatus.COMPLETED }
    val progress = if (items.isEmpty()) 0f else completedCount.toFloat() / items.size.toFloat()

    Scaffold(
        topBar = { TopAppBar(title = { Text(stringResource(R.string.today_title)) }) },
        snackbarHost = { SnackbarHost(snackbarHostState) },
        floatingActionButton = {
            FloatingActionButton(onClick = onAddClick) {
                Icon(Icons.Default.Add, contentDescription = stringResource(R.string.nav_create))
            }
        }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp)
        ) {
            Text(
                text = stringResource(R.string.today_progress_format, completedCount, items.size),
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

            if (conflictCount > 0) {
                Card(
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.errorContainer),
                    elevation = CardDefaults.cardElevation(defaultElevation = 0.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            Icons.Default.Warning,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.error
                        )
                        Text(
                            text = stringResource(R.string.today_conflict_warning, conflictCount),
                            color = MaterialTheme.colorScheme.onErrorContainer,
                            style = MaterialTheme.typography.bodyMedium
                        )
                    }
                }
                Spacer(modifier = Modifier.height(10.dp))
            }

            errorMessage?.let { msg ->
                Text(
                    msg,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodySmall
                )
                Spacer(modifier = Modifier.height(8.dp))
            }

            if (items.isEmpty()) {
                Column(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.Center,
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(
                        stringResource(R.string.today_empty_title),
                        style = MaterialTheme.typography.titleLarge
                    )
                    Spacer(modifier = Modifier.height(4.dp))
                    Text(
                        stringResource(R.string.today_empty_subtitle),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            } else {
                LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    items(items, key = { it.occurrence.id }) { item ->
                        val dismissState = rememberSwipeToDismissBoxState(
                            confirmValueChange = { value ->
                                when (value) {
                                    SwipeToDismissBoxValue.StartToEnd -> {
                                        markStatus(
                                            item,
                                            OccurrenceStatus.COMPLETED,
                                            context.getString(R.string.today_marked_done, item.scheduleName)
                                        )
                                        false
                                    }
                                    SwipeToDismissBoxValue.EndToStart -> {
                                        markStatus(
                                            item,
                                            OccurrenceStatus.SKIPPED,
                                            context.getString(R.string.today_marked_skipped, item.scheduleName)
                                        )
                                        false
                                    }
                                    SwipeToDismissBoxValue.Settled -> false
                                }
                            }
                        )

                        SwipeToDismissBox(
                            state = dismissState,
                            backgroundContent = {},
                            content = {
                                TodayItemCard(
                                    item = item,
                                    hasWorkoutExercises = item.occurrence.scheduleId in workoutScheduleIds,
                                    onClick = { onItemClick(item.occurrence.scheduleId) },
                                    onOpenWorkout = {
                                        onOpenWorkout(item.occurrence.id, item.occurrence.scheduleId)
                                    },
                                    onDone = {
                                        markStatus(
                                            item,
                                            OccurrenceStatus.COMPLETED,
                                            context.getString(R.string.today_marked_done, item.scheduleName)
                                        )
                                    },
                                    onSkip = {
                                        markStatus(
                                            item,
                                            OccurrenceStatus.SKIPPED,
                                            context.getString(R.string.today_marked_skipped, item.scheduleName)
                                        )
                                    },
                                    onUndo = {
                                        markStatus(
                                            item,
                                            OccurrenceStatus.PENDING,
                                            "",
                                            showUndoSnackbar = false
                                        )
                                    },
                                    onStartTimer = { timerItem = item }
                                )
                            }
                        )
                    }
                    item { Spacer(modifier = Modifier.height(80.dp)) }
                }
            }
        }
    }

    timerItem?.let { active ->
        val durationSec = (active.target as? TargetSpec.Duration)?.seconds?.toInt() ?: 1500
        TimerDialog(
            title = active.scheduleName,
            initialSeconds = durationSec,
            onDismiss = { timerItem = null },
            onComplete = { elapsed ->
                repository.recordOccurrence(
                    occurrenceId = active.occurrence.id,
                    status = OccurrenceStatus.COMPLETED,
                    value = elapsed.toDouble(),
                    note = "Completed via focus timer"
                )
                timerItem = null
                refresh()
            }
        )
    }
}

@Composable
private fun TodayItemCard(
    item: TodayItem,
    hasWorkoutExercises: Boolean,
    onClick: () -> Unit,
    onOpenWorkout: () -> Unit,
    onDone: () -> Unit,
    onSkip: () -> Unit,
    onUndo: () -> Unit,
    onStartTimer: () -> Unit
) {
    val isDone = item.occurrence.status == OccurrenceStatus.COMPLETED
    val isSkipped = item.occurrence.status == OccurrenceStatus.SKIPPED
    val isFinished = isDone || isSkipped

    val statusText = when {
        item.isDoneEarly -> stringResource(R.string.today_done_early)
        else -> item.occurrence.status.name.lowercase().replaceFirstChar { it.uppercase() }
    }

    // Use solid opaque surface colors with 0.dp elevation to avoid the inner shadow box artifact.
    Card(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick),
        colors = CardDefaults.cardColors(
            containerColor = when {
                isDone -> MaterialTheme.colorScheme.primaryContainer
                isSkipped -> MaterialTheme.colorScheme.surfaceVariant
                else -> MaterialTheme.colorScheme.surface
            }
        ),
        border = if (!isFinished) {
            BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant)
        } else {
            null
        },
        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp)
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = item.scheduleName,
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                    Text(
                        text = item.ruleSummary,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    if (item.scheduleDescription.isNotBlank()) {
                        Spacer(modifier = Modifier.height(2.dp))
                        Text(
                            text = item.scheduleDescription,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 2
                        )
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (isFinished) {
                        IconButton(onClick = onUndo) {
                            Icon(
                                Icons.AutoMirrored.Filled.Undo,
                                contentDescription = stringResource(R.string.action_undo),
                                tint = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    } else {
                        if (hasWorkoutExercises) {
                            IconButton(onClick = onOpenWorkout) {
                                Icon(
                                    Icons.Default.FitnessCenter,
                                    contentDescription = stringResource(R.string.workout_open_session),
                                    tint = MaterialTheme.colorScheme.primary
                                )
                            }
                        }
                        if (item.target is TargetSpec.Duration) {
                            IconButton(onClick = onStartTimer) {
                                Icon(
                                    Icons.Default.Timer,
                                    contentDescription = stringResource(R.string.action_start_timer)
                                )
                            }
                        }
                        IconButton(onClick = onDone) {
                            Icon(
                                Icons.Default.Check,
                                contentDescription = stringResource(R.string.action_done),
                                tint = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        IconButton(onClick = onSkip) {
                            Icon(
                                Icons.Default.Close,
                                contentDescription = stringResource(R.string.action_skip)
                            )
                        }
                    }
                }
            }
            Spacer(modifier = Modifier.height(8.dp))
            Text(
                text = "${stringResource(R.string.today_streak_badge, item.currentStreak.toInt())}  •  ${stringResource(R.string.today_score_badge, item.consistencyScore)}  •  $statusText",
                style = MaterialTheme.typography.labelMedium,
                color = if (isDone) {
                    MaterialTheme.colorScheme.onPrimaryContainer
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                }
            )
        }
    }
}
