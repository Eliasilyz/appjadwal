package com.cadence.habits.alarms

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.ActiveRestTimer
import com.cadence.habits.core.UpcomingAlarm

object AlarmScheduler {
    private const val MAX_SCHEDULED_ALARMS = 12u
    private const val REST_TIMER_REQUEST_CODE = 9001

    fun scheduleRestTimer(context: Context, timer: ActiveRestTimer, scheduleId: String?) {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val intent = Intent(context, RestTimerReceiver::class.java).apply {
            putExtra(NotificationHelper.EXTRA_EXERCISE_NAME, timer.exerciseName)
            putExtra(NotificationHelper.EXTRA_SET_NUMBER, timer.setNumber.toInt())
            putExtra(NotificationHelper.EXTRA_OCCURRENCE_ID, timer.occurrenceId)
            scheduleId?.let { putExtra(NotificationHelper.EXTRA_SCHEDULE_ID, it) }
        }
        val pi = PendingIntent.getBroadcast(
            context,
            REST_TIMER_REQUEST_CODE,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        if (canScheduleExact(context)) {
            try {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, timer.endEpochMs, pi)
            } catch (_: SecurityException) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, timer.endEpochMs, pi)
            }
        } else {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, timer.endEpochMs, pi)
        }
    }

    fun cancelRestTimer(context: Context) {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val intent = Intent(context, RestTimerReceiver::class.java)
        val existing = PendingIntent.getBroadcast(
            context,
            REST_TIMER_REQUEST_CODE,
            intent,
            PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE
        )
        if (existing != null) {
            am.cancel(existing)
            existing.cancel()
        }
    }

    fun canScheduleExact(context: Context): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return true
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        return am.canScheduleExactAlarms()
    }

    fun rescheduleNearestAlarms(context: Context, repository: CoreRepository): Int {
        val alarms = repository.getUpcomingAlarms(MAX_SCHEDULED_ALARMS).getOrElse { emptyList() }
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val useExact = canScheduleExact(context)

        // Cancel previously registered slots so completed/deleted occurrences never fire.
        for (i in 0 until MAX_SCHEDULED_ALARMS.toInt()) {
            val cancelIntent = Intent(context, AlarmReceiver::class.java)
            val existing = PendingIntent.getBroadcast(
                context,
                i + 1000,
                cancelIntent,
                PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE
            )
            if (existing != null) {
                am.cancel(existing)
                existing.cancel()
            }
        }

        alarms.forEachIndexed { index, alarm ->
            scheduleAlarm(context, am, alarm, index + 1000, useExact)
        }
        return alarms.size
    }

    fun scheduleSnooze(
        context: Context,
        occurrenceId: String,
        scheduleId: String,
        scheduleName: String,
        category: String,
        minutes: Int
    ) {
        val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val triggerMs = System.currentTimeMillis() + minutes * 60_000L
        val intent = Intent(context, AlarmReceiver::class.java).apply {
            putExtra(NotificationHelper.EXTRA_OCCURRENCE_ID, occurrenceId)
            putExtra(NotificationHelper.EXTRA_SCHEDULE_ID, scheduleId)
            putExtra(NotificationHelper.EXTRA_SCHEDULE_NAME, scheduleName)
            putExtra(NotificationHelper.EXTRA_CATEGORY, category)
            putExtra(NotificationHelper.EXTRA_FULL_SCREEN, false)
            putExtra(NotificationHelper.EXTRA_STREAK_RISK, false)
        }
        val pi = PendingIntent.getBroadcast(
            context,
            occurrenceId.hashCode() + 50,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        if (canScheduleExact(context)) {
            try {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerMs, pi)
            } catch (_: SecurityException) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerMs, pi)
            }
        } else {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerMs, pi)
        }
    }

    private fun scheduleAlarm(
        context: Context,
        am: AlarmManager,
        alarm: UpcomingAlarm,
        requestCode: Int,
        useExact: Boolean
    ) {
        val intent = Intent(context, AlarmReceiver::class.java).apply {
            putExtra(NotificationHelper.EXTRA_OCCURRENCE_ID, alarm.occurrenceId)
            putExtra(NotificationHelper.EXTRA_SCHEDULE_ID, alarm.scheduleId)
            putExtra(NotificationHelper.EXTRA_SCHEDULE_NAME, alarm.scheduleName)
            putExtra(NotificationHelper.EXTRA_CATEGORY, alarm.category)
            putExtra(NotificationHelper.EXTRA_FULL_SCREEN, alarm.fullScreenAlarm)
            putExtra(NotificationHelper.EXTRA_STREAK_RISK, alarm.isStreakAtRisk)
        }
        val pi = PendingIntent.getBroadcast(
            context,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        if (useExact) {
            try {
                am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alarm.triggerAtEpochMs, pi)
            } catch (_: SecurityException) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alarm.triggerAtEpochMs, pi)
            }
        } else {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alarm.triggerAtEpochMs, pi)
        }
    }
}
