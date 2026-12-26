package com.cadence.habits

import android.app.Application
import com.cadence.habits.alarms.AlarmScheduler
import com.cadence.habits.alarms.NotificationHelper
import com.cadence.habits.bridge.CoreRepository

class HabitApp : Application() {
    lateinit var repository: CoreRepository
        private set

    override fun onCreate() {
        super.onCreate()
        repository = CoreRepository(this)
        NotificationHelper.createChannels(this)
        AlarmScheduler.rescheduleNearestAlarms(this, repository)
    }
}
