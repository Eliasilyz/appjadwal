package com.cadence.habits.ui.screens

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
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
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.cadence.habits.R
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.alarms.NotificationHelper
import com.cadence.habits.bridge.CoreRepository

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DiagnosticsScreen(
    repository: CoreRepository,
    onBack: () -> Unit
) {
    val context = LocalContext.current
    var testSent by remember { mutableStateOf(false) }

    val notifGranted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
    } else {
        true
    }
    val exactGranted = AlarmScheduler.canScheduleExact(context)
    val pm = context.getSystemService(Context.POWER_SERVICE) as PowerManager
    val batteryExempt = pm.isIgnoringBatteryOptimizations(context.packageName)
    val upcomingCount = remember { repository.getUpcomingAlarms().getOrElse { emptyList() }.size }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.diagnostics_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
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
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            StatusCard(
                label = stringResource(R.string.diagnostics_notif_permission),
                value = stringResource(if (notifGranted) R.string.diagnostics_granted else R.string.diagnostics_denied),
                ok = notifGranted
            )
            StatusCard(
                label = stringResource(R.string.diagnostics_exact_alarm),
                value = stringResource(if (exactGranted) R.string.diagnostics_granted else R.string.diagnostics_denied),
                ok = exactGranted
            )
            if (!exactGranted) {
                Text(
                    text = stringResource(R.string.diagnostics_exact_alarm_fallback),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error
                )
            }
            StatusCard(
                label = stringResource(R.string.diagnostics_battery_opt),
                value = stringResource(if (batteryExempt) R.string.diagnostics_exempt else R.string.diagnostics_restricted),
                ok = batteryExempt
            )
            Text(
                text = stringResource(R.string.diagnostics_upcoming_count, upcomingCount),
                style = MaterialTheme.typography.bodyMedium
            )
            Text(
                text = stringResource(R.string.diagnostics_oem_hint),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            OutlinedButton(
                onClick = {
                    val intent = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                    runCatching { context.startActivity(intent) }
                },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(stringResource(R.string.action_open_settings))
            }

            Button(
                onClick = {
                    NotificationHelper.showTestNotification(context)
                    testSent = true
                },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text(stringResource(R.string.action_test_notification))
            }

            if (testSent) {
                Text(
                    text = stringResource(R.string.diagnostics_test_sent),
                    color = MaterialTheme.colorScheme.primary,
                    style = MaterialTheme.typography.bodySmall
                )
            }
        }
    }
}

@Composable
private fun StatusCard(label: String, value: String, ok: Boolean) {
    Card(modifier = Modifier.fillMaxWidth()) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(label, style = MaterialTheme.typography.labelMedium)
            Text(
                value,
                style = MaterialTheme.typography.titleMedium,
                color = if (ok) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error
            )
        }
    }
}
