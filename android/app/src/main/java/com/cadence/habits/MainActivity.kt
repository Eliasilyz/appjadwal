package com.cadence.habits

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import com.cadence.habits.ui.navigation.AppNav
import com.cadence.habits.ui.theme.CadenceTheme

class MainActivity : ComponentActivity() {
    private val requestNotifPermission =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* Handled via diagnostics */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                requestNotifPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }

        val repo = (application as HabitApp).repository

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
