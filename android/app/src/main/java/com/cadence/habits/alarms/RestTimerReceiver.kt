package com.cadence.habits.alarms

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import com.cadence.habits.HabitApp

/**
 * Fires when a workout rest timer reaches its scheduled end timestamp.
 * Works when the screen is off or the app is in the background because it is
 * driven by AlarmManager rather than an in-memory UI timer.
 */
class RestTimerReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val exerciseName = intent.getStringExtra(NotificationHelper.EXTRA_EXERCISE_NAME) ?: "Workout"
        val setNumber = intent.getIntExtra(NotificationHelper.EXTRA_SET_NUMBER, 0)
        val scheduleId = intent.getStringExtra(NotificationHelper.EXTRA_SCHEDULE_ID)
        val occurrenceId = intent.getStringExtra(NotificationHelper.EXTRA_OCCURRENCE_ID)

        // Clear any expired timer record from the Rust core database.
        val app = context.applicationContext as? HabitApp
        app?.repository?.getActiveRestTimer()

        NotificationHelper.showRestFinishedNotification(
            context = context,
            exerciseName = exerciseName,
            setNumber = setNumber,
            scheduleId = scheduleId,
            occurrenceId = occurrenceId
        )
    }
}
