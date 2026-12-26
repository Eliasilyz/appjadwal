package com.cadence.habits.alarms

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.cadence.habits.HabitApp

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val action = intent.action ?: return
        val validActions = setOf(
            Intent.ACTION_BOOT_COMPLETED,
            Intent.ACTION_MY_PACKAGE_REPLACED,
            Intent.ACTION_TIME_CHANGED,
            Intent.ACTION_TIMEZONE_CHANGED,
            "android.app.action.SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED"
        )
        if (action !in validActions) return

        val app = context.applicationContext as? HabitApp ?: return
        app.repository.syncOccurrences()
        AlarmScheduler.rescheduleNearestAlarms(context, app.repository)
    }
}
