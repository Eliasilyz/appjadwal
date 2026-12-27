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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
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
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.Priority
import com.cadence.habits.core.RecurrencePattern
import com.cadence.habits.core.RecurrenceRule
import com.cadence.habits.core.ReminderConfig
import com.cadence.habits.core.Schedule
import com.cadence.habits.core.SchedulePreview
import com.cadence.habits.core.ScheduleStatus
import com.cadence.habits.core.TargetSpec
import com.cadence.habits.core.TimeOfDay

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ScheduleEditorScreen(
    repository: CoreRepository,
    scheduleId: String?,
    onDone: () -> Unit
) {
    var advancedMode by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    var description by remember { mutableStateOf("") }
    var category by remember { mutableStateOf("Health") }
    var intervalText by remember { mutableStateOf("1") }
    var hourText by remember { mutableStateOf("08") }
    var minuteText by remember { mutableStateOf("00") }
    var mode by remember { mutableStateOf("days") } // "days" | "hourly" | "once"
    var activeStartHour by remember { mutableStateOf("08") }
    var activeEndHour by remember { mutableStateOf("20") }
    var graceMinutes by remember { mutableStateOf("60") }
    var thresholdPct by remember { mutableStateOf("80") }
    var rolling by remember { mutableStateOf(false) }
    var reminderEnabled by remember { mutableStateOf(true) }
    var fullScreenAlarm by remember { mutableStateOf(false) }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var preview by remember { mutableStateOf<SchedulePreview?>(null) }

    LaunchedEffect(scheduleId) {
        if (scheduleId != null) {
            repository.getSchedule(scheduleId).getOrNull()?.let { existing ->
                name = existing.name
                description = existing.description
                category = existing.category
                rolling = existing.rule.relativeToLastCompletion
                graceMinutes = existing.rule.gracePeriodMinutes.toString()
                thresholdPct = existing.rule.dailySuccessThresholdPct.toString()
                reminderEnabled = existing.reminders.firstOrNull()?.enabled ?: true
                fullScreenAlarm = existing.reminders.firstOrNull()?.fullScreenAlarm ?: false
                when (val p = existing.rule.pattern) {
                    is RecurrencePattern.EveryNDays -> {
                        mode = "days"
                        intervalText = p.intervalDays.toString()
                        hourText = p.atTime.hour.toString().padStart(2, '0')
                        minuteText = p.atTime.minute.toString().padStart(2, '0')
                    }
                    is RecurrencePattern.EveryNMinutes -> {
                        mode = "hourly"
                        intervalText = (p.intervalMinutes / 60u).coerceAtLeast(1u).toString()
                        activeStartHour = p.activeStart.hour.toString().padStart(2, '0')
                        activeEndHour = p.activeEnd.hour.toString().padStart(2, '0')
                    }
                    is RecurrencePattern.Once -> mode = "once"
                    else -> {}
                }
            }
        }
    }

    fun buildSchedule(): Schedule {
        val interval = (intervalText.toUIntOrNull() ?: 1u).coerceAtLeast(1u)
        val hour = (hourText.toUByteOrNull() ?: 8.toUByte()).coerceAtMost(23.toUByte())
        val minute = (minuteText.toUByteOrNull() ?: 0.toUByte()).coerceAtMost(59.toUByte())
        val pattern = when (mode) {
            "hourly" -> RecurrencePattern.EveryNMinutes(
                intervalMinutes = interval * 60u,
                activeStart = TimeOfDay((activeStartHour.toUByteOrNull() ?: 8.toUByte()).coerceAtMost(23.toUByte()), 0.toUByte()),
                activeEnd = TimeOfDay((activeEndHour.toUByteOrNull() ?: 20.toUByte()).coerceAtMost(23.toUByte()), 0.toUByte())
            )
            "once" -> RecurrencePattern.Once
            else -> RecurrencePattern.EveryNDays(
                intervalDays = interval,
                atTime = TimeOfDay(hour, minute)
            )
        }
        val rule = RecurrenceRule(
            pattern = pattern,
            timezone = repository.systemTimezoneId(),
            relativeToLastCompletion = rolling,
            gracePeriodMinutes = graceMinutes.toUIntOrNull() ?: 60u,
            dailySuccessThresholdPct = (thresholdPct.toUByteOrNull() ?: 80.toUByte()).coerceIn(1.toUByte(), 100.toUByte()),
            windowDurationMinutes = 60u
        )
        val reminders = if (reminderEnabled) {
            listOf(
                ReminderConfig(
                    id = "rem_primary",
                    offsetMinutes = 0,
                    repeatIntervalMinutes = 15u,
                    maxRepeats = 2u,
                    enabled = true,
                    fullScreenAlarm = fullScreenAlarm,
                    soundEnabled = true,
                    vibrateEnabled = true
                )
            )
        } else {
            emptyList()
        }
        return Schedule(
            id = scheduleId ?: "",
            name = name.trim(),
            description = description.trim(),
            category = category.trim().ifBlank { "General" },
            icon = "check_circle",
            colorHex = "#4F46E5",
            target = TargetSpec.YesNo,
            rule = rule,
            reminders = reminders,
            startDate = repository.todayIso(),
            endDate = null,
            endAfterCount = null,
            priority = Priority.MEDIUM,
            status = ScheduleStatus.ACTIVE,
            chainNextScheduleId = null,
            ruleVersion = 1u,
            createdAtUtc = "",
            updatedAtUtc = ""
        )
    }

    LaunchedEffect(mode, intervalText, hourText, minuteText, activeStartHour, activeEndHour, rolling) {
        preview = repository.previewRule(buildSchedule(), 5u).getOrNull()
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(stringResource(if (scheduleId == null) R.string.nav_create else R.string.nav_edit))
                },
                navigationIcon = {
                    IconButton(onClick = onDone) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.action_back))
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
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = !advancedMode,
                    onClick = { advancedMode = false },
                    label = { Text(stringResource(R.string.editor_simple_mode)) }
                )
                FilterChip(
                    selected = advancedMode,
                    onClick = { advancedMode = true },
                    label = { Text(stringResource(R.string.editor_advanced_mode)) }
                )
            }

            OutlinedTextField(
                value = name,
                onValueChange = { name = it },
                label = { Text(stringResource(R.string.editor_name_label)) },
                placeholder = { Text(stringResource(R.string.editor_name_hint)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )
            OutlinedTextField(
                value = description,
                onValueChange = { description = it },
                label = { Text(stringResource(R.string.editor_description_label)) },
                modifier = Modifier.fillMaxWidth()
            )
            OutlinedTextField(
                value = category,
                onValueChange = { category = it },
                label = { Text(stringResource(R.string.editor_category_label)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )

            Text(stringResource(R.string.editor_recurrence_label), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(selected = mode == "days", onClick = { mode = "days" }, label = { Text("Every N days") })
                FilterChip(selected = mode == "hourly", onClick = { mode = "hourly" }, label = { Text("Every N hours") })
                FilterChip(selected = mode == "once", onClick = { mode = "once" }, label = { Text("Once") })
            }

            if (mode != "once") {
                OutlinedTextField(
                    value = intervalText,
                    onValueChange = { intervalText = it.filter(Char::isDigit) },
                    label = { Text(stringResource(R.string.editor_interval_label)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
            }
            if (mode == "days") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = hourText,
                        onValueChange = { hourText = it.filter(Char::isDigit).take(2) },
                        label = { Text("Hour") },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedTextField(
                        value = minuteText,
                        onValueChange = { minuteText = it.filter(Char::isDigit).take(2) },
                        label = { Text("Minute") },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                }
            }
            if (mode == "hourly") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = activeStartHour,
                        onValueChange = { activeStartHour = it.filter(Char::isDigit).take(2) },
                        label = { Text(stringResource(R.string.editor_active_start_label)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedTextField(
                        value = activeEndHour,
                        onValueChange = { activeEndHour = it.filter(Char::isDigit).take(2) },
                        label = { Text(stringResource(R.string.editor_active_end_label)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                }
            }

            if (advancedMode) {
                OutlinedTextField(
                    value = graceMinutes,
                    onValueChange = { graceMinutes = it.filter(Char::isDigit) },
                    label = { Text(stringResource(R.string.editor_grace_period_label)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                OutlinedTextField(
                    value = thresholdPct,
                    onValueChange = { thresholdPct = it.filter(Char::isDigit).take(3) },
                    label = { Text(stringResource(R.string.editor_threshold_label)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth()
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(stringResource(R.string.editor_rolling_label))
                    Switch(checked = rolling, onCheckedChange = { rolling = it })
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(stringResource(R.string.editor_fullscreen_alarm))
                    Switch(checked = fullScreenAlarm, onCheckedChange = { fullScreenAlarm = it })
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(stringResource(R.string.editor_reminder_enabled))
                Switch(checked = reminderEnabled, onCheckedChange = { reminderEnabled = it })
            }

            preview?.let { p ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Text(stringResource(R.string.editor_preview_title), style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Bold)
                        Text(p.summarySentence, color = MaterialTheme.colorScheme.primary)
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(stringResource(R.string.editor_next_occurrences_title), style = MaterialTheme.typography.labelMedium)
                        p.nextOccurrencesLocal.forEach { slot ->
                            Text("• $slot", style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
            }

            errorMessage?.let { Text(it, color = MaterialTheme.colorScheme.error) }

            Button(
                onClick = {
                    val s = buildSchedule()
                    val result = if (scheduleId == null) repository.createSchedule(s) else repository.updateSchedule(s)
                    result
                        .onSuccess { onDone() }
                        .onFailure { errorMessage = it.message }
                },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(stringResource(R.string.action_save))
            }
        }
    }
}
