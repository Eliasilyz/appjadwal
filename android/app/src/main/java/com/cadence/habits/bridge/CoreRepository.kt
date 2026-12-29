package com.cadence.habits.bridge

import android.content.Context
import com.cadence.habits.core.ActiveRestTimer
import com.cadence.habits.core.AppSettings
import com.cadence.habits.core.BackupPreview
import com.cadence.habits.core.CadenceCore
import com.cadence.habits.core.ConflictWarning
import com.cadence.habits.core.CoreException
import com.cadence.habits.core.HeatmapDay
import com.cadence.habits.core.Occurrence
import com.cadence.habits.core.OccurrenceStatus
import com.cadence.habits.core.RecordWorkoutSetResult
import com.cadence.habits.core.Schedule
import com.cadence.habits.core.ScheduleException
import com.cadence.habits.core.SchedulePreview
import com.cadence.habits.core.ScheduleStatus
import com.cadence.habits.core.StatsSummary
import com.cadence.habits.core.StreakInfo
import com.cadence.habits.core.TemplateInfo
import com.cadence.habits.core.TodayItem
import com.cadence.habits.core.UpcomingAlarm
import com.cadence.habits.core.WorkoutExercise
import com.cadence.habits.core.WorkoutSessionState
import com.cadence.habits.core.computeRestRemainingSeconds
import com.cadence.habits.core.healthCheck
import com.cadence.habits.core.previewScheduleRule
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime

/**
 * Thin Kotlin wrapper over the UniFFI Rust core.
 * Contains zero business logic; maps errors cleanly into [Result].
 */
class CoreRepository(context: Context) {
    private val dbPath = context.getDatabasePath("cadence.db").apply {
        parentFile?.mkdirs()
    }.absolutePath

    private val core: CadenceCore = CadenceCore.open(dbPath)

    fun nowUtcIso(): String = Instant.now().toString()

    fun nowEpochMs(): Long = System.currentTimeMillis()

    fun todayIso(): String = LocalDate.now().toString()

    fun currentOffsetSeconds(): Int = ZonedDateTime.now().offset.totalSeconds

    fun systemTimezoneId(): String = ZoneId.systemDefault().id

    fun getHealthStatus(): String = runCatching { healthCheck() }
        .getOrElse { "Core unavailable: ${it.message}" }

    fun getSettings(): Result<AppSettings> = runCore { core.getSettings() }

    fun saveSettings(settings: AppSettings): Result<Unit> = runCore {
        core.saveSettings(settings)
    }

    fun listTemplates(): List<TemplateInfo> = core.listTemplates(todayIso())

    fun previewRule(schedule: Schedule, count: UInt = 5u): Result<SchedulePreview> = runCore {
        previewScheduleRule(schedule, nowUtcIso(), count, systemTimezoneId())
    }

    fun createSchedule(schedule: Schedule): Result<Schedule> = runCore {
        core.createSchedule(schedule, nowUtcIso())
    }

    fun updateSchedule(schedule: Schedule): Result<Schedule> = runCore {
        core.updateSchedule(schedule, nowUtcIso())
    }

    fun setScheduleStatus(scheduleId: String, status: ScheduleStatus): Result<Schedule> = runCore {
        core.setScheduleStatus(scheduleId, status, nowUtcIso())
    }

    fun deleteSchedule(scheduleId: String): Result<Unit> = runCore {
        core.deleteSchedule(scheduleId)
    }

    fun getSchedule(scheduleId: String): Result<Schedule?> = runCore {
        core.getSchedule(scheduleId)
    }

    fun listSchedules(includeArchived: Boolean = false): Result<List<Schedule>> = runCore {
        core.listSchedules(includeArchived)
    }

    fun syncOccurrences(horizonDays: UInt = 30u): Result<Unit> = runCore {
        core.syncOccurrences(nowUtcIso(), horizonDays)
    }

    fun getTodayItems(logicalDate: String = todayIso()): Result<List<TodayItem>> = runCore {
        core.getTodayItems(logicalDate, nowUtcIso())
    }

    fun recordOccurrence(
        occurrenceId: String,
        status: OccurrenceStatus,
        value: Double? = null,
        note: String = "",
        skipReason: String? = null
    ): Result<StreakInfo> = runCore {
        core.recordOccurrence(
            occurrenceId = occurrenceId,
            status = status,
            value = value,
            note = note,
            timestampUtc = nowUtcIso(),
            tzOffsetSeconds = currentOffsetSeconds(),
            skipReason = skipReason
        )
    }

    fun rescheduleOccurrence(
        occurrenceId: String,
        newStartUtc: String,
        newEndUtc: String
    ): Result<Occurrence> = runCore {
        core.rescheduleOccurrence(occurrenceId, newStartUtc, newEndUtc)
    }

    fun getStreak(scheduleId: String): Result<StreakInfo> = runCore {
        core.getStreak(scheduleId)
    }

    fun getHeatmap(startDate: String, endDate: String): Result<List<HeatmapDay>> = runCore {
        core.getHeatmap(startDate, endDate)
    }

    fun getStats(
        periodLabel: String,
        startDate: String,
        endDate: String,
        prevStartDate: String,
        prevEndDate: String
    ): Result<StatsSummary> = runCore {
        core.getStats(
            periodLabel,
            startDate,
            endDate,
            prevStartDate,
            prevEndDate,
            systemTimezoneId()
        )
    }

    fun detectConflicts(logicalDate: String = todayIso()): Result<List<ConflictWarning>> = runCore {
        core.detectConflictsForDate(logicalDate)
    }

    fun getUpcomingAlarms(maxCount: UInt = 16u): Result<List<UpcomingAlarm>> = runCore {
        core.getUpcomingAlarms(nowUtcIso(), maxCount)
    }

    fun addException(exception: ScheduleException): Result<ScheduleException> = runCore {
        core.addException(exception)
    }

    fun listExceptions(): Result<List<ScheduleException>> = runCore {
        core.listExceptions()
    }

    fun exportBackupJson(): Result<String> = runCore {
        core.exportBackupJson(nowUtcIso())
    }

    fun validateBackupJson(json: String): Result<BackupPreview> = runCore {
        core.validateBackupJson(json)
    }

    fun importBackupJson(json: String): Result<Unit> = runCore {
        core.importBackupJson(json)
    }

    fun exportCsv(): Result<String> = runCore {
        core.exportCsv()
    }

    fun saveWorkoutExercise(exercise: WorkoutExercise): Result<WorkoutExercise> = runCore {
        core.saveWorkoutExercise(exercise)
    }

    fun listWorkoutExercises(scheduleId: String): Result<List<WorkoutExercise>> = runCore {
        core.listWorkoutExercises(scheduleId)
    }

    fun deleteWorkoutExercise(exerciseId: String): Result<Unit> = runCore {
        core.deleteWorkoutExercise(exerciseId)
    }

    fun getWorkoutSession(occurrenceId: String): Result<WorkoutSessionState> = runCore {
        core.getWorkoutSession(occurrenceId, nowEpochMs())
    }

    fun recordWorkoutSet(
        occurrenceId: String,
        exerciseId: String,
        setNumber: UInt,
        actualValue: UInt,
        targetValue: UInt
    ): Result<RecordWorkoutSetResult> = runCore {
        core.recordWorkoutSet(
            occurrenceId = occurrenceId,
            exerciseId = exerciseId,
            setNumber = setNumber,
            actualValue = actualValue,
            targetValue = targetValue,
            timestampUtc = nowUtcIso(),
            tzOffsetSeconds = currentOffsetSeconds(),
            nowEpochMs = nowEpochMs()
        )
    }

    fun getActiveRestTimer(): Result<ActiveRestTimer?> = runCore {
        core.getActiveRestTimer(nowEpochMs())
    }

    fun adjustRestTimer(deltaSeconds: Int): Result<ActiveRestTimer?> = runCore {
        core.adjustRestTimer(deltaSeconds, nowEpochMs())
    }

    fun skipRestTimer(): Result<Unit> = runCore {
        core.skipRestTimer()
    }

    fun restRemainingSeconds(endEpochMs: Long, nowEpochMs: Long = System.currentTimeMillis()): UInt =
        computeRestRemainingSeconds(endEpochMs, nowEpochMs)

    private inline fun <T> runCore(block: () -> T): Result<T> = try {
        Result.success(block())
    } catch (e: CoreException) {
        Result.failure(e)
    } catch (e: Exception) {
        Result.failure(e)
    }
}
