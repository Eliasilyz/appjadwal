package com.cadence.habits.ui.screens

import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.AppSettings
import com.cadence.habits.core.BackupPreview
import com.cadence.habits.core.Weekday

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    repository: CoreRepository,
    onOpenDiagnostics: () -> Unit,
    onThemeChanged: (String, Boolean) -> Unit
) {
    val context = LocalContext.current
    var settings by remember { mutableStateOf(repository.getSettings().getOrElse { AppSettings.default() }) }
    var statusMessage by remember { mutableStateOf<String?>(null) }
    var isError by remember { mutableStateOf(false) }
    var pendingImportJson by remember { mutableStateOf<String?>(null) }
    var pendingImportPreview by remember { mutableStateOf<BackupPreview?>(null) }
    val coreHealth = remember { repository.getHealthStatus() }

    val exportPickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("application/json")
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        repository.exportBackupJson()
            .onSuccess { json ->
                runCatching {
                    val stream = context.contentResolver.openOutputStream(uri)
                        ?: error("Unable to open destination file.")
                    stream.bufferedWriter(Charsets.UTF_8).use { it.write(json) }
                }.onSuccess {
                    val displayName = context.contentResolver.query(
                        uri,
                        arrayOf(OpenableColumns.DISPLAY_NAME),
                        null,
                        null,
                        null
                    )?.use { cursor ->
                        if (cursor.moveToFirst()) cursor.getString(0) else null
                    } ?: "schedule-backup-${repository.todayIso()}.json"
                    val location = uri.lastPathSegment ?: uri.toString()
                    statusMessage = context.getString(R.string.export_success, displayName, location)
                    isError = false
                }.onFailure { err ->
                    statusMessage = context.getString(
                        R.string.export_error_write,
                        err.message ?: "Unknown error"
                    )
                    isError = true
                }
            }
            .onFailure { err ->
                statusMessage = context.getString(
                    R.string.export_error_write,
                    err.message ?: "Unknown error"
                )
                isError = true
            }
    }

    val importPickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val rawJson = runCatching {
            context.contentResolver.openInputStream(uri)?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }
        }.getOrNull()

        if (rawJson.isNullOrBlank()) {
            statusMessage = context.getString(R.string.import_error_read)
            isError = true
            return@rememberLauncherForActivityResult
        }

        repository.validateBackupJson(rawJson)
            .onSuccess { preview ->
                pendingImportJson = rawJson
                pendingImportPreview = preview
                statusMessage = null
                isError = false
            }
            .onFailure { err ->
                pendingImportJson = null
                pendingImportPreview = null
                statusMessage = context.getString(
                    R.string.import_error_invalid,
                    err.message ?: "Unknown error"
                )
                isError = true
            }
    }

    fun persist(updated: AppSettings) {
        settings = updated
        repository.saveSettings(updated)
            .onSuccess { isError = false }
            .onFailure {
                statusMessage = it.message
                isError = true
            }
        onThemeChanged(updated.themeMode, updated.dynamicColorEnabled)
    }

    Scaffold(
        topBar = { TopAppBar(title = { Text(stringResource(R.string.settings_title)) }) }
    ) { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(stringResource(R.string.settings_core_status), style = MaterialTheme.typography.labelMedium)
                    Text(coreHealth, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary)
                }
            }

            Text(stringResource(R.string.settings_theme_label), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("system" to "System", "light" to "Light", "dark" to "Dark").forEach { (key, label) ->
                    FilterChip(
                        selected = settings.themeMode == key,
                        onClick = { persist(settings.copy(themeMode = key)) },
                        label = { Text(label) }
                    )
                }
            }

            ToggleRow(stringResource(R.string.settings_dynamic_color), settings.dynamicColorEnabled) {
                persist(settings.copy(dynamicColorEnabled = it))
            }

            Text(stringResource(R.string.settings_week_start), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = settings.weekStart == Weekday.MONDAY,
                    onClick = { persist(settings.copy(weekStart = Weekday.MONDAY)) },
                    label = { Text("Monday") }
                )
                FilterChip(
                    selected = settings.weekStart == Weekday.SUNDAY,
                    onClick = { persist(settings.copy(weekStart = Weekday.SUNDAY)) },
                    label = { Text("Sunday") }
                )
            }

            ToggleRow(stringResource(R.string.settings_quiet_hours), settings.quietHoursEnabled) {
                persist(settings.copy(quietHoursEnabled = it))
            }
            ToggleRow(stringResource(R.string.settings_morning_summary), settings.morningSummaryEnabled) {
                persist(settings.copy(morningSummaryEnabled = it))
            }
            ToggleRow(stringResource(R.string.settings_evening_summary), settings.eveningSummaryEnabled) {
                persist(settings.copy(eveningSummaryEnabled = it))
            }
            ToggleRow(stringResource(R.string.settings_streak_risk), settings.streakRiskAlertEnabled) {
                persist(settings.copy(streakRiskAlertEnabled = it))
            }

            Button(onClick = onOpenDiagnostics, modifier = Modifier.fillMaxWidth()) {
                Text(stringResource(R.string.settings_diagnostics_item))
            }

            Text(stringResource(R.string.settings_data_section), style = MaterialTheme.typography.titleSmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                OutlinedButton(
                    onClick = {
                        exportPickerLauncher.launch("schedule-backup-${repository.todayIso()}.json")
                    },
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.action_export_json))
                }
                OutlinedButton(
                    onClick = {
                        repository.exportCsv()
                            .onSuccess {
                                statusMessage = "CSV export ready (${it.length} bytes)"
                                isError = false
                            }
                            .onFailure {
                                statusMessage = it.message
                                isError = true
                            }
                    },
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.action_export_csv))
                }
            }

            OutlinedButton(
                onClick = { importPickerLauncher.launch(arrayOf("application/json", "text/plain", "*/*")) },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(stringResource(R.string.action_import_json))
            }

            statusMessage?.let {
                Text(
                    it,
                    style = MaterialTheme.typography.bodySmall,
                    color = if (isError) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary
                )
            }
        }
    }

    val preview = pendingImportPreview
    val jsonToImport = pendingImportJson
    if (preview != null && jsonToImport != null) {
        AlertDialog(
            onDismissRequest = {
                pendingImportJson = null
                pendingImportPreview = null
            },
            title = { Text(stringResource(R.string.import_confirm_title)) },
            text = {
                Text(
                    stringResource(
                        R.string.import_confirm_body,
                        preview.scheduleCount.toInt(),
                        preview.occurrenceCount.toInt(),
                        preview.logCount.toInt(),
                        preview.workoutExerciseCount.toInt(),
                        preview.workoutSetLogCount.toInt()
                    )
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        pendingImportJson = null
                        pendingImportPreview = null
                        repository.importBackupJson(jsonToImport)
                            .onSuccess {
                                val refreshed = repository.getSettings().getOrElse { settings }
                                settings = refreshed
                                onThemeChanged(refreshed.themeMode, refreshed.dynamicColorEnabled)
                                AlarmScheduler.cancelRestTimer(context)
                                val alarmCount = AlarmScheduler.rescheduleNearestAlarms(context, repository)
                                statusMessage = context.getString(R.string.import_success, alarmCount)
                                isError = false
                            }
                            .onFailure { err ->
                                statusMessage = context.getString(
                                    R.string.import_error_invalid,
                                    err.message ?: "Unknown error"
                                )
                                isError = true
                            }
                    }
                ) {
                    Text(stringResource(R.string.import_confirm_action))
                }
            },
            dismissButton = {
                TextButton(
                    onClick = {
                        pendingImportJson = null
                        pendingImportPreview = null
                    }
                ) {
                    Text(stringResource(R.string.action_cancel))
                }
            }
        )
    }
}

@Composable
private fun ToggleRow(label: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(label, style = MaterialTheme.typography.bodyMedium)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

private fun AppSettings.Companion.default(): AppSettings = AppSettings(
    weekStart = Weekday.MONDAY,
    dayStartHour = 0.toUByte(),
    quietHoursEnabled = false,
    quietStartHour = 22.toUByte(),
    quietEndHour = 7.toUByte(),
    morningSummaryEnabled = true,
    morningSummaryHour = 8.toUByte(),
    eveningSummaryEnabled = true,
    eveningSummaryHour = 21.toUByte(),
    streakRiskAlertEnabled = true,
    themeMode = "system",
    dynamicColorEnabled = true,
    defaultTimezone = "UTC"
)
