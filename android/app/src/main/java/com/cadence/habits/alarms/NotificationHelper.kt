package com.cadence.habits.alarms

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.cadence.habits.MainActivity
import com.cadence.habits.R

object NotificationHelper {
    const val CHANNEL_PREFIX = "cadence_cat_"
    const val CHANNEL_DEFAULT = "cadence_cat_general"
    const val CHANNEL_SUMMARY = "cadence_summary"
    const val CHANNEL_REST_TIMER = "cadence_rest_timer"

    const val ACTION_DONE = "com.cadence.habits.ACTION_DONE"
    const val ACTION_SKIP = "com.cadence.habits.ACTION_SKIP"
    const val ACTION_SNOOZE = "com.cadence.habits.ACTION_SNOOZE"
    const val ACTION_START_TIMER = "com.cadence.habits.ACTION_START_TIMER"

    const val EXTRA_OCCURRENCE_ID = "occurrence_id"
    const val EXTRA_SCHEDULE_ID = "schedule_id"
    const val EXTRA_SCHEDULE_NAME = "schedule_name"
    const val EXTRA_CATEGORY = "category"
    const val EXTRA_NOTIFICATION_ID = "notification_id"
    const val EXTRA_SNOOZE_MINUTES = "snooze_minutes"
    const val EXTRA_FULL_SCREEN = "full_screen"
    const val EXTRA_STREAK_RISK = "streak_risk"
    const val EXTRA_EXERCISE_NAME = "exercise_name"
    const val EXTRA_SET_NUMBER = "set_number"

    const val REST_FINISHED_NOTIFICATION_ID = 99002

    fun createChannels(context: Context) {
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

        val defaultChannel = NotificationChannel(
            CHANNEL_DEFAULT,
            context.getString(R.string.notif_channel_default_name),
            NotificationManager.IMPORTANCE_HIGH
        ).apply {
            description = context.getString(R.string.notif_channel_default_desc)
            enableVibration(true)
        }

        val summaryChannel = NotificationChannel(
            CHANNEL_SUMMARY,
            context.getString(R.string.notif_channel_summary_name),
            NotificationManager.IMPORTANCE_DEFAULT
        ).apply {
            description = context.getString(R.string.notif_channel_summary_desc)
        }

        val restChannel = NotificationChannel(
            CHANNEL_REST_TIMER,
            context.getString(R.string.notif_channel_rest_name),
            NotificationManager.IMPORTANCE_HIGH
        ).apply {
            description = context.getString(R.string.notif_channel_rest_desc)
            enableVibration(true)
            vibrationPattern = longArrayOf(0, 300, 150, 300)
        }

        manager.createNotificationChannel(defaultChannel)
        manager.createNotificationChannel(summaryChannel)
        manager.createNotificationChannel(restChannel)
    }

    fun ensureCategoryChannel(context: Context, category: String): String {
        val safeId = CHANNEL_PREFIX + category.lowercase().replace(Regex("[^a-z0-9]"), "_").ifBlank { "general" }
        val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (manager.getNotificationChannel(safeId) == null) {
            val channel = NotificationChannel(
                safeId,
                "$category Reminders",
                NotificationManager.IMPORTANCE_HIGH
            ).apply {
                description = context.getString(R.string.notif_channel_default_desc)
                enableVibration(true)
            }
            manager.createNotificationChannel(channel)
        }
        return safeId
    }

    fun showReminderNotification(
        context: Context,
        occurrenceId: String,
        scheduleId: String,
        scheduleName: String,
        category: String,
        fullScreen: Boolean,
        streakAtRisk: Boolean
    ) {
        val channelId = ensureCategoryChannel(context, category)
        val notifId = occurrenceId.hashCode()

        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(EXTRA_SCHEDULE_ID, scheduleId)
            putExtra(EXTRA_OCCURRENCE_ID, occurrenceId)
        }
        val openPending = PendingIntent.getActivity(
            context,
            notifId,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val donePending = actionPendingIntent(context, ACTION_DONE, notifId + 1, occurrenceId, scheduleId, notifId, 0)
        val snooze15Pending = actionPendingIntent(context, ACTION_SNOOZE, notifId + 2, occurrenceId, scheduleId, notifId, 15)
        val skipPending = actionPendingIntent(context, ACTION_SKIP, notifId + 3, occurrenceId, scheduleId, notifId, 0)

        val body = if (streakAtRisk) {
            context.getString(R.string.notif_streak_at_risk)
        } else {
            context.getString(R.string.notif_reminder_body)
        }

        val builder = NotificationCompat.Builder(context, channelId)
            .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
            .setContentTitle(scheduleName)
            .setContentText(body)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setContentIntent(openPending)
            .addAction(0, context.getString(R.string.action_done), donePending)
            .addAction(0, context.getString(R.string.action_snooze_15), snooze15Pending)
            .addAction(0, context.getString(R.string.action_skip), skipPending)

        if (fullScreen) {
            builder.setCategory(NotificationCompat.CATEGORY_ALARM)
            builder.setFullScreenIntent(openPending, true)
        }

        runCatching {
            NotificationManagerCompat.from(context).notify(notifId, builder.build())
        }
    }

    fun showRestFinishedNotification(
        context: Context,
        exerciseName: String,
        setNumber: Int,
        scheduleId: String?,
        occurrenceId: String?
    ) {
        val openIntent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
            scheduleId?.let { putExtra(EXTRA_SCHEDULE_ID, it) }
            occurrenceId?.let { putExtra(EXTRA_OCCURRENCE_ID, it) }
        }
        val openPending = PendingIntent.getActivity(
            context,
            REST_FINISHED_NOTIFICATION_ID,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        val body = if (setNumber > 0) {
            context.getString(R.string.notif_rest_finished_body_set, exerciseName, setNumber)
        } else {
            context.getString(R.string.notif_rest_finished_body, exerciseName)
        }

        val builder = NotificationCompat.Builder(context, CHANNEL_REST_TIMER)
            .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
            .setContentTitle(context.getString(R.string.notif_rest_finished_title))
            .setContentText(body)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_ALARM)
            .setDefaults(NotificationCompat.DEFAULT_SOUND or NotificationCompat.DEFAULT_VIBRATE)
            .setVibrate(longArrayOf(0, 300, 150, 300))
            .setAutoCancel(true)
            .setContentIntent(openPending)

        runCatching {
            NotificationManagerCompat.from(context).notify(REST_FINISHED_NOTIFICATION_ID, builder.build())
        }
    }

    fun showTestNotification(context: Context) {
        val builder = NotificationCompat.Builder(context, CHANNEL_DEFAULT)
            .setSmallIcon(android.R.drawable.ic_lock_idle_alarm)
            .setContentTitle(context.getString(R.string.notif_test_title))
            .setContentText(context.getString(R.string.notif_test_body))
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)

        runCatching {
            NotificationManagerCompat.from(context).notify(99001, builder.build())
        }
    }

    private fun actionPendingIntent(
        context: Context,
        action: String,
        requestCode: Int,
        occurrenceId: String,
        scheduleId: String,
        notificationId: Int,
        snoozeMinutes: Int
    ): PendingIntent {
        val intent = Intent(context, NotificationActionReceiver::class.java).apply {
            this.action = action
            putExtra(EXTRA_OCCURRENCE_ID, occurrenceId)
            putExtra(EXTRA_SCHEDULE_ID, scheduleId)
            putExtra(EXTRA_NOTIFICATION_ID, notificationId)
            putExtra(EXTRA_SNOOZE_MINUTES, snoozeMinutes)
        }
        return PendingIntent.getBroadcast(
            context,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }
}
