package com.cadence.habits

import android.app.Application
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.alarms.NotificationHelper
import com.cadence.habits.bridge.CoreRepository

class HabitApp : Application() {
    var repositoryOrNull: CoreRepository? = null
        private set

    val repository: CoreRepository
        get() = repositoryOrNull ?: error("Repository failed to initialize: ${startupError?.message}")

    var startupError: Throwable? = null
        private set

    override fun onCreate() {
        super.onCreate()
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
        }
    }
}
