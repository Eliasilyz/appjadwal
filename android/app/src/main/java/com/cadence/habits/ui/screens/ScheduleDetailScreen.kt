package com.cadence.habits.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.Schedule
import com.cadence.habits.core.ScheduleStatus
import com.cadence.habits.core.StreakInfo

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

    fun load() {
        schedule = repository.getSchedule(scheduleId).getOrNull()
        streak = repository.getStreak(scheduleId).getOrNull()
    }

    LaunchedEffect(scheduleId) { load() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(schedule?.name ?: stringResource(R.string.nav_detail)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.action_back))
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
                .padding(16.dp),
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
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    MetricCard(stringResource(R.string.detail_current_streak), st.currentStreak.toString(), Modifier.weight(1f))
                    MetricCard(stringResource(R.string.detail_best_streak), st.bestStreak.toString(), Modifier.weight(1f))
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    MetricCard(stringResource(R.string.detail_freezes), "${st.freezesAvailable}/2", Modifier.weight(1f))
                    MetricCard(stringResource(R.string.detail_consistency), "${st.consistencyScore}", Modifier.weight(1f))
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

            schedule?.let { s ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = {
                        val next = if (s.status == ScheduleStatus.PAUSED) ScheduleStatus.ACTIVE else ScheduleStatus.PAUSED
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
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error)
                    ) {
                        Text(stringResource(R.string.action_delete))
                    }
                }
            }
        }
    }
}

@Composable
private fun MetricCard(label: String, value: String, modifier: Modifier = Modifier) {
    Card(modifier = modifier) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            Text(value, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
        }
    }
}
