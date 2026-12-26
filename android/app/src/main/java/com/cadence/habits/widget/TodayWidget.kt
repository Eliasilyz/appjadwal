package com.cadence.habits.widget

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.GlanceTheme
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.Column
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import com.cadence.habits.HabitApp
import com.cadence.habits.R
import com.cadence.habits.core.OccurrenceStatus

class TodayWidget : GlanceAppWidget() {
    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val app = context.applicationContext as? HabitApp
        val items = app?.repository?.getTodayItems()?.getOrElse { emptyList() } ?: emptyList()
        val pending = items.filter { it.occurrence.status == OccurrenceStatus.PENDING }.take(4)
        val completedCount = items.count { it.occurrence.status == OccurrenceStatus.COMPLETED }

        provideContent {
            GlanceTheme {
                WidgetContent(
                    title = context.getString(R.string.widget_today_label),
                    progress = context.getString(R.string.today_progress_format, completedCount, items.size),
                    emptyText = context.getString(R.string.widget_empty),
                    pendingTitles = pending.map { "${it.scheduleName} (${it.currentStreak}d)" }
                )
            }
        }
    }
}

@Composable
private fun WidgetContent(
    title: String,
    progress: String,
    emptyText: String,
    pendingTitles: List<String>
) {
    Column(
        modifier = GlanceModifier
            .fillMaxSize()
            .background(GlanceTheme.colors.surface)
            .padding(12.dp)
    ) {
        Text(
            text = title,
            style = TextStyle(fontWeight = FontWeight.Bold, color = GlanceTheme.colors.onSurface)
        )
        Text(
            text = progress,
            style = TextStyle(color = GlanceTheme.colors.primary)
        )
        Spacer(modifier = GlanceModifier.height(8.dp))
        if (pendingTitles.isEmpty()) {
            Text(
                text = emptyText,
                style = TextStyle(color = GlanceTheme.colors.onSurfaceVariant)
            )
        } else {
            pendingTitles.forEach { line ->
                Text(
                    text = "• $line",
                    style = TextStyle(color = GlanceTheme.colors.onSurface)
                )
            }
        }
    }
}

class TodayWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = TodayWidget()
}
