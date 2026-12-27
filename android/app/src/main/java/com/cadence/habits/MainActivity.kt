package com.cadence.habits

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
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

        val app = application as HabitApp
        val savedCrash = runCatching {
            if (app.crashLogFile.exists()) app.crashLogFile.readText() else null
        }.getOrNull()

        if (!savedCrash.isNullOrBlank()) {
            showNativeCrashView(savedCrash) {
                runCatching { app.crashLogFile.delete() }
                recreate()
            }
            return
        }

        val startupErr = app.startupError
        val repo = app.repositoryOrNull
        if (startupErr != null || repo == null) {
            val details = startupErr?.stackTraceToString() ?: "Repository instance is null."
            showNativeCrashView(details, null)
            return
        }

        runCatching { enableEdgeToEdge() }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) {
                runCatching { requestNotifPermission.launch(Manifest.permission.POST_NOTIFICATIONS) }
            }
        }

        try {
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
        } catch (t: Throwable) {
            val details = t.stackTraceToString()
            runCatching { app.crashLogFile.writeText(details) }
            showNativeCrashView(details, null)
        }
    }

    /**
     * Pure Android View fallback (no Compose) so crashes inside Compose, Material3,
     * Navigation, or UniFFI are always visible on-device.
     */
    private fun showNativeCrashView(details: String, onRetry: (() -> Unit)?) {
        val pad = (16 * resources.displayMetrics.density).toInt()
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(pad, pad * 2, pad, pad)
            setBackgroundColor(Color.WHITE)
        }

        val title = TextView(this).apply {
            text = "Cadence Crash Report"
            textSize = 20f
            setTextColor(Color.parseColor("#B91C1C"))
        }

        val copyBtn = Button(this).apply {
            text = "Copy Error Details"
            setOnClickListener {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
                cm.setPrimaryClip(ClipData.newPlainText("Cadence Error", details))
                text = "Copied!"
            }
        }

        root.addView(title)
        root.addView(copyBtn)

        if (onRetry != null) {
            val clearBtn = Button(this).apply {
                text = "Clear & Retry"
                setOnClickListener { onRetry() }
            }
            root.addView(clearBtn)
        }

        val logText = TextView(this).apply {
            text = details
            textSize = 11f
            setTextColor(Color.BLACK)
            setTextIsSelectable(true)
        }
        val scroll = ScrollView(this).apply {
            addView(logText)
        }
        root.addView(scroll)
        setContentView(root)
    }
}
