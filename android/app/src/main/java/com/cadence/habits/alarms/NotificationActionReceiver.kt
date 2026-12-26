package com.cadence.habits.alarms

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationManagerCompat
import com.cadence.habits.HabitApp
import com.cadence.habits.core.OccurrenceStatus

class NotificationActionReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as? HabitApp ?: return
        val occurrenceId = intent.getStringExtra(NotificationHelper.EXTRA_OCCURRENCE_ID) ?: return
        val scheduleId = intent.getStringExtra(NotificationHelper.EXTRA_SCHEDULE_ID) ?: return
        val notificationId = intent.getIntExtra(NotificationHelper.EXTRA_NOTIFICATION_ID, -1)

        when (intent.action) {
            NotificationHelper.ACTION_DONE -> {
                app.repository.recordOccurrence(occurrenceId, OccurrenceStatus.COMPLETED)
                AlarmScheduler.rescheduleNearestAlarms(context, app.repository)
            }
            NotificationHelper.ACTION_SKIP -> {
                app.repository.recordOccurrence(
                    occurrenceId,
                    OccurrenceStatus.SKIPPED,
                    skipReason = "Skipped from notification"
                )
                AlarmScheduler.rescheduleNearestAlarms(context, app.repository)
            }
            NotificationHelper.ACTION_SNOOZE -> {
                val mins = intent.getIntExtra(NotificationHelper.EXTRA_SNOOZE_MINUTES, 15).coerceAtLeast(1)
                val name = app.repository.getSchedule(scheduleId).getOrNull()?.name ?: "Reminder"
                val category = app.repository.getSchedule(scheduleId).getOrNull()?.category ?: "General"
                AlarmScheduler.scheduleSnooze(context, occurrenceId, scheduleId, name, category, mins)
            }
        }

        if (notificationId != -1) {
            NotificationManagerCompat.from(context).cancel(notificationId)
        }
    }
}
