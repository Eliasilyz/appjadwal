package com.cadence.habits.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.AppSettings
import com.cadence.habits.core.Weekday

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(
    repository: CoreRepository,
    onOpenDiagnostics: () -> Unit,
    onThemeChanged: (String, Boolean) -> Unit
) {
    var settings by remember { mutableStateOf(repository.getSettings().getOrElse { AppSettings.default() }) }
    var statusMessage by remember { mutableStateOf<String?>(null) }
    val coreHealth = remember { repository.getHealthStatus() }

    fun persist(updated: AppSettings) {
        settings = updated
        repository.saveSettings(updated)
            .onFailure { statusMessage = it.message }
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
                        repository.exportBackupJson()
                            .onSuccess { statusMessage = "JSON backup ready (${it.length} bytes)" }
                            .onFailure { statusMessage = it.message }
                    },
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.action_export_json))
                }
                OutlinedButton(
                    onClick = {
                        repository.exportCsv()
                            .onSuccess { statusMessage = "CSV export ready (${it.length} bytes)" }
                            .onFailure { statusMessage = it.message }
                    },
                    modifier = Modifier.weight(1f)
                ) {
                    Text(stringResource(R.string.action_export_csv))
                }
            }

            statusMessage?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary) }
        }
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
