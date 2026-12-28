package com.cadence.habits.ui.screens

import android.app.DatePickerDialog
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
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.platform.LocalContext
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
import com.cadence.habits.core.TimeMode
import com.cadence.habits.core.TimeOfDay
import java.time.LocalDate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ScheduleEditorScreen(
    repository: CoreRepository,
    scheduleId: String?,
    onDone: () -> Unit
) {
    val context = LocalContext.current
    val todayDate = remember { LocalDate.now() }
    val yesterdayStr = remember { todayDate.minusDays(1).toString() }
    val todayStr = remember { todayDate.toString() }
    val tomorrowStr = remember { todayDate.plusDays(1).toString() }

    var advancedMode by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    var description by remember { mutableStateOf("") }
    var category by remember { mutableStateOf("Health") }
    var startDateText by remember { mutableStateOf(todayStr) }
    var intervalText by remember { mutableStateOf("1") }
    var hourText by remember { mutableStateOf("23") }
    var minuteText by remember { mutableStateOf("00") }
    var mode by remember { mutableStateOf("days") } // "days" | "hourly" | "once"
    var timeMode by remember { mutableStateOf(TimeMode.BY_TIME) }
    var activeStartHour by remember { mutableStateOf("08") }
    var activeEndHour by remember { mutableStateOf("20") }
    var graceMinutes by remember { mutableStateOf("60") }
    var thresholdPct by remember { mutableStateOf("80") }
    var rolling by remember { mutableStateOf(false) }
    var reminderEnabled by remember { mutableStateOf(true) }
    var reminderBefore1 by remember { mutableStateOf("120") }
    var reminderBefore2 by remember { mutableStateOf("30") }
    var fullScreenAlarm by remember { mutableStateOf(false) }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var preview by remember { mutableStateOf<SchedulePreview?>(null) }

    LaunchedEffect(scheduleId) {
        if (scheduleId != null) {
            repository.getSchedule(scheduleId).getOrNull()?.let { existing ->
                name = existing.name
                description = existing.description
                category = existing.category
                startDateText = existing.startDate.ifBlank { todayStr }
                timeMode = existing.rule.timeMode
                rolling = existing.rule.relativeToLastCompletion
                graceMinutes = existing.rule.gracePeriodMinutes.toString()
                thresholdPct = existing.rule.dailySuccessThresholdPct.toString()
                reminderEnabled = existing.reminders.any { it.enabled }
                fullScreenAlarm = existing.reminders.firstOrNull()?.fullScreenAlarm ?: false
                if (existing.rule.timeMode == TimeMode.BY_TIME && existing.reminders.isNotEmpty()) {
                    val sortedOffsets = existing.reminders
                        .filter { it.offsetMinutes < 0 }
                        .map { kotlin.math.abs(it.offsetMinutes) }
                        .sortedDescending()
                    if (sortedOffsets.isNotEmpty()) {
                        reminderBefore1 = sortedOffsets[0].toString()
                    }
                    if (sortedOffsets.size >= 2) {
                        reminderBefore2 = sortedOffsets[1].toString()
                    }
                }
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

    fun isValidIsoDate(text: String): Boolean = runCatching {
        LocalDate.parse(text.trim())
    }.isSuccess

    fun openDatePicker() {
        val current = runCatching { LocalDate.parse(startDateText.trim()) }.getOrElse { todayDate }
        DatePickerDialog(
            context,
            { _, year, monthZeroBased, dayOfMonth ->
                startDateText = LocalDate.of(year, monthZeroBased + 1, dayOfMonth).toString()
                errorMessage = null
            },
            current.year,
            current.monthValue - 1,
            current.dayOfMonth
        ).show()
    }

    fun buildSchedule(): Schedule {
        val interval = (intervalText.toUIntOrNull() ?: 1u).coerceAtLeast(1u)
        val hour = (hourText.toUByteOrNull() ?: 23.toUByte()).coerceAtMost(23.toUByte())
        val minute = (minuteText.toUByteOrNull() ?: 0.toUByte()).coerceAtMost(59.toUByte())
        val pattern = when (mode) {
            "hourly" -> RecurrencePattern.EveryNMinutes(
                intervalMinutes = interval * 60u,
                activeStart = TimeOfDay(
                    (activeStartHour.toUByteOrNull() ?: 8.toUByte()).coerceAtMost(23.toUByte()),
                    0.toUByte()
                ),
                activeEnd = TimeOfDay(
                    (activeEndHour.toUByteOrNull() ?: 20.toUByte()).coerceAtMost(23.toUByte()),
                    0.toUByte()
                )
            )
            "once" -> RecurrencePattern.Once
            else -> RecurrencePattern.EveryNDays(
                intervalDays = interval,
                atTime = TimeOfDay(hour, minute)
            )
        }
        val effectiveTimeMode = if (mode == "hourly") TimeMode.AT_TIME else timeMode
        val rule = RecurrenceRule(
            pattern = pattern,
            timezone = repository.systemTimezoneId(),
            relativeToLastCompletion = rolling,
            gracePeriodMinutes = graceMinutes.toUIntOrNull() ?: 60u,
            dailySuccessThresholdPct = (thresholdPct.toUByteOrNull() ?: 80.toUByte())
                .coerceIn(1.toUByte(), 100.toUByte()),
            windowDurationMinutes = 60u,
            timeMode = effectiveTimeMode
        )
        val reminders = if (!reminderEnabled) {
            emptyList()
        } else if (effectiveTimeMode == TimeMode.BY_TIME) {
            val offsets = listOfNotNull(
                reminderBefore1.toIntOrNull()?.takeIf { it > 0 },
                reminderBefore2.toIntOrNull()?.takeIf { it > 0 }
            ).distinct().sortedDescending()
            offsets.map { mins ->
                ReminderConfig(
                    id = "rem_before_$mins",
                    offsetMinutes = -mins,
                    repeatIntervalMinutes = null,
                    maxRepeats = 0u,
                    enabled = true,
                    fullScreenAlarm = fullScreenAlarm,
                    soundEnabled = true,
                    vibrateEnabled = true
                )
            }
        } else {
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
        }
        val safeStartDate = if (isValidIsoDate(startDateText)) startDateText.trim() else todayStr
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
            startDate = safeStartDate,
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

    LaunchedEffect(
        mode,
        timeMode,
        intervalText,
        hourText,
        minuteText,
        activeStartHour,
        activeEndHour,
        rolling,
        startDateText
    ) {
        if (isValidIsoDate(startDateText)) {
            preview = repository.previewRule(buildSchedule(), 5u).getOrNull()
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(stringResource(if (scheduleId == null) R.string.nav_create else R.string.nav_edit))
                },
                navigationIcon = {
                    IconButton(onClick = onDone) {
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
                placeholder = { Text(stringResource(R.string.editor_description_hint)) },
                minLines = 3,
                maxLines = 8,
                modifier = Modifier.fillMaxWidth()
            )
            OutlinedTextField(
                value = category,
                onValueChange = { category = it },
                label = { Text(stringResource(R.string.editor_category_label)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth()
            )

            Text(stringResource(R.string.editor_start_date_label), style = MaterialTheme.typography.titleSmall)
            Text(
                text = stringResource(R.string.editor_start_date_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedTextField(
                    value = startDateText,
                    onValueChange = { startDateText = it },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                OutlinedButton(onClick = { openDatePicker() }) {
                    Text(stringResource(R.string.editor_pick_date))
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = startDateText.trim() == yesterdayStr,
                    onClick = { startDateText = yesterdayStr },
                    label = { Text(stringResource(R.string.editor_start_date_yesterday)) }
                )
                FilterChip(
                    selected = startDateText.trim() == todayStr,
                    onClick = { startDateText = todayStr },
                    label = { Text(stringResource(R.string.editor_start_date_today)) }
                )
                FilterChip(
                    selected = startDateText.trim() == tomorrowStr,
                    onClick = { startDateText = tomorrowStr },
                    label = { Text(stringResource(R.string.editor_start_date_tomorrow)) }
                )
            }

            Text(stringResource(R.string.editor_recurrence_label), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(selected = mode == "days", onClick = { mode = "days" }, label = { Text("Every N days") })
                FilterChip(selected = mode == "hourly", onClick = { mode = "hourly" }, label = { Text("Every N hours") })
                FilterChip(selected = mode == "once", onClick = { mode = "once" }, label = { Text("Once") })
            }

            if (mode != "hourly") {
                Text(stringResource(R.string.editor_time_mode_label), style = MaterialTheme.typography.titleSmall)
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(
                        selected = timeMode == TimeMode.BY_TIME,
                        onClick = { timeMode = TimeMode.BY_TIME },
                        label = { Text(stringResource(R.string.editor_time_mode_by_time)) }
                    )
                    FilterChip(
                        selected = timeMode == TimeMode.AT_TIME,
                        onClick = { timeMode = TimeMode.AT_TIME },
                        label = { Text(stringResource(R.string.editor_time_mode_at_time)) }
                    )
                }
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

            if (reminderEnabled && mode != "hourly" && timeMode == TimeMode.BY_TIME) {
                Text(
                    text = stringResource(R.string.editor_deadline_reminders_label),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = reminderBefore1,
                        onValueChange = { reminderBefore1 = it.filter(Char::isDigit) },
                        label = { Text(stringResource(R.string.editor_reminder_before_1)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                    OutlinedTextField(
                        value = reminderBefore2,
                        onValueChange = { reminderBefore2 = it.filter(Char::isDigit) },
                        label = { Text(stringResource(R.string.editor_reminder_before_2)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f)
                    )
                }
            }

            preview?.let { p ->
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Text(
                            stringResource(R.string.editor_preview_title),
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.Bold
                        )
                        Text(p.summarySentence, color = MaterialTheme.colorScheme.primary)
                        Spacer(modifier = Modifier.height(4.dp))
                        Text(
                            stringResource(R.string.editor_next_occurrences_title),
                            style = MaterialTheme.typography.labelMedium
                        )
                        p.nextOccurrencesLocal.forEach { slot ->
                            Text("• $slot", style = MaterialTheme.typography.bodySmall)
                        }
                    }
                }
            }

            errorMessage?.let { Text(it, color = MaterialTheme.colorScheme.error) }

            Button(
                onClick = {
                    if (!isValidIsoDate(startDateText)) {
                        errorMessage = context.getString(R.string.editor_error_invalid_date)
                        return@Button
                    }
                    val s = buildSchedule()
                    val result = if (scheduleId == null) {
                        repository.createSchedule(s)
                    } else {
                        repository.updateSchedule(s)
                    }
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
