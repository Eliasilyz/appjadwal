package com.cadence.habits

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.cadence.habits.ui.navigation.AppNav
import com.cadence.habits.ui.theme.CadenceTheme

class MainActivity : ComponentActivity() {
    private val requestNotifPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* Handled via diagnostics */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        val app = application as HabitApp
        val startupErr = app.startupError
        val repo = app.repositoryOrNull

        if (startupErr != null || repo == null) {
            val details = startupErr?.stackTraceToString() ?: "Repository instance is null."
            setContent {
                CadenceTheme {
                    StartupErrorScreen(details = details)
                }
            }
            return
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                runCatching { requestNotifPermission.launch(Manifest.permission.POST_NOTIFICATIONS) }
            }
        }

        setContent {
            val initialSettings = remember { repo.getSettings().getOrNull() }
            var themeMode by remember { mutableStateOf(initialSettings?.themeMode ?: "system") }
            var dynamicColor by remember { mutableStateOf(initialSettings?.dynamicColorEnabled ?: true) }

            CadenceTheme(themeMode = themeMode, dynamicColor = dynamicColor) {
                AppNav(
                    repository = repo,
                    onThemeChanged = { mode, dynamic ->
                        themeMode = mode
                        dynamicColor = dynamic
                    }
                )
            }
        }
    }
}

@Composable
private fun StartupErrorScreen(details: String) {
    val context = LocalContext.current
    Scaffold { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Text(
                text = "Cadence failed to start",
                style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.error
            )
            Text(
                text = "Copy the error below to diagnose the issue on this device:",
                style = MaterialTheme.typography.bodyMedium
            )
            Button(
                onClick = {
                    val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                    cm.setPrimaryClip(ClipData.newPlainText("Cadence Error", details))
                },
                modifier = Modifier.fillMaxWidth()
            ) {
                Text("Copy Error Details")
            }
            Text(
                text = details,
                style = MaterialTheme.typography.bodySmall
            )
        }
    }
}
