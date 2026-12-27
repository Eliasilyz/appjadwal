package com.cadence.habits

import android.app.Application
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.alarms.NotificationHelper
import com.cadence.habits.bridge.CoreRepository
import java.io.File

class HabitApp : Application() {
    var repositoryOrNull: CoreRepository? = null
        private set

    val repository: CoreRepository
        get() = repositoryOrNull ?: error("Repository failed to initialize: ${startupError?.message}")

    var startupError: Throwable? = null
        private set

    val crashLogFile: File
        get() = File(filesDir, "last_crash.txt")

    override fun onCreate() {
        super.onCreate()

        val previousHandler = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, throwable ->
            runCatching {
                val report = buildString {
                    appendLine("Thread: ${thread.name}")
                    appendLine("Exception: ${throwable::class.java.name}: ${throwable.message}")
                    appendLine()
                    appendLine(throwable.stackTraceToString())
                }
                crashLogFile.writeText(report)
            }
            previousHandler?.uncaughtException(thread, throwable)
        }

        try {
            NotificationHelper.createChannels(this)
        } catch (_: Throwable) {
            // Non-fatal during startup; surfaced in Diagnostics screen
        }

        try {
            val repo = CoreRepository(this)
            repositoryOrNull = repo
            runCatching {
                AlarmScheduler.rescheduleNearestAlarms(this, repo)
            }
        } catch (t: Throwable) {
            startupError = t
            runCatching { crashLogFile.writeText(t.stackTraceToString()) }
        }
    }
}
