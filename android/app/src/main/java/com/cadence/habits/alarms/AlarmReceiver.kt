package com.cadence.habits.alarms

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.cadence.habits.HabitApp

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val occurrenceId = intent.getStringExtra(NotificationHelper.EXTRA_OCCURRENCE_ID) ?: return
        val scheduleId = intent.getStringExtra(NotificationHelper.EXTRA_SCHEDULE_ID) ?: return
        val scheduleName = intent.getStringExtra(NotificationHelper.EXTRA_SCHEDULE_NAME) ?: "Reminder"
        val category = intent.getStringExtra(NotificationHelper.EXTRA_CATEGORY) ?: "General"
        val fullScreen = intent.getBooleanExtra(NotificationHelper.EXTRA_FULL_SCREEN, false)
        val streakRisk = intent.getBooleanExtra(NotificationHelper.EXTRA_STREAK_RISK, false)

        NotificationHelper.showReminderNotification(
            context = context,
            occurrenceId = occurrenceId,
            scheduleId = scheduleId,
            scheduleName = scheduleName,
            category = category,
            fullScreen = fullScreen,
            streakAtRisk = streakRisk
        )

        // Refill nearest upcoming alarms after each firing.
        val app = context.applicationContext as? HabitApp ?: return
        AlarmScheduler.rescheduleNearestAlarms(context, app.repository)
    }
}
