package com.cadence.habits.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.HeatmapDay
import com.cadence.habits.core.OccurrenceStatus
import com.cadence.habits.core.TodayItem
import java.time.Instant
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle
import java.util.Locale

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun CalendarScreen(repository: CoreRepository) {
    val today = remember { LocalDate.now() }
    var currentMonth by remember { mutableStateOf(YearMonth.from(today)) }
    var selectedDate by remember { mutableStateOf(today) }
    var days by remember { mutableStateOf<List<HeatmapDay>>(emptyList()) }
    var selectedItems by remember { mutableStateOf<List<TodayItem>>(emptyList()) }

    val timeFormatter = remember {
        DateTimeFormatter.ofPattern("HH:mm", Locale.ENGLISH).withZone(ZoneId.systemDefault())
    }
    val dateHeaderFormatter = remember {
        DateTimeFormatter.ofPattern("EEE, MMM d, yyyy", Locale.ENGLISH)
    }

    LaunchedEffect(currentMonth) {
        val monthStart = currentMonth.atDay(1)
        val monthEnd = currentMonth.atEndOfMonth()
        days = repository.getHeatmap(monthStart.toString(), monthEnd.toString())
            .getOrElse { emptyList() }
    }

    LaunchedEffect(selectedDate) {
        selectedItems = repository.getTodayItems(selectedDate.toString())
            .getOrElse { emptyList() }
    }

    val dayMap = remember(days) { days.associateBy { it.date } }
    val monthTitle = remember(currentMonth) {
        val monthName = currentMonth.month.getDisplayName(TextStyle.FULL, Locale.ENGLISH)
        "$monthName ${currentMonth.year}"
    }
    val weekdayHeaders = remember { listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun") }

    // Leading empty cells so day 1 aligns under Mon (1) .. Sun (7).
    val firstDayOfMonth = currentMonth.atDay(1)
    val leadingEmptyCount = firstDayOfMonth.dayOfWeek.value - 1
    val daysInMonth = currentMonth.lengthOfMonth()
    val totalCells = leadingEmptyCount + daysInMonth
    val rows = (totalCells + 6) / 7

    val doneColor = MaterialTheme.colorScheme.primary
    val partialColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.45f)
    val missedColor = MaterialTheme.colorScheme.errorContainer
    val upcomingColor = MaterialTheme.colorScheme.surface
    val noScheduleColor = MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f)
    val borderSubtle = MaterialTheme.colorScheme.outlineVariant

    Scaffold(
        topBar = { TopAppBar(title = { Text(stringResource(R.string.calendar_title)) }) }
    ) { padding ->
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    IconButton(onClick = { currentMonth = currentMonth.minusMonths(1) }) {
                        Icon(
                            Icons.AutoMirrored.Filled.KeyboardArrowLeft,
                            contentDescription = stringResource(R.string.calendar_prev_month)
                        )
                    }
                    Text(
                        text = monthTitle,
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.SemiBold
                    )
                    IconButton(onClick = { currentMonth = currentMonth.plusMonths(1) }) {
                        Icon(
                            Icons.AutoMirrored.Filled.KeyboardArrowRight,
                            contentDescription = stringResource(R.string.calendar_next_month)
                        )
                    }
                }
            }

            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    weekdayHeaders.forEach { label ->
                        Text(
                            text = label,
                            modifier = Modifier.weight(1f),
                            textAlign = TextAlign.Center,
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }

            item {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    for (r in 0 until rows) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            for (c in 0 until 7) {
                                val cellIndex = r * 7 + c
                                val dayNum = cellIndex - leadingEmptyCount + 1
                                if (dayNum < 1 || dayNum > daysInMonth) {
                                    Spacer(modifier = Modifier.weight(1f).aspectRatio(1f))
                                } else {
                                    val date = currentMonth.atDay(dayNum)
                                    val entry = dayMap[date.toString()]
                                    val isFuture = date.isAfter(today)
                                    val isSelected = date == selectedDate
                                    val isToday = date == today

                                    val cellColor: Color
                                    val textColor: Color
                                    var cellBorder: BorderStroke? = null

                                    when {
                                        entry == null || entry.total == 0u -> {
                                            cellColor = if (isFuture) upcomingColor else noScheduleColor
                                            textColor = MaterialTheme.colorScheme.onSurfaceVariant
                                            if (isFuture) {
                                                cellBorder = BorderStroke(1.dp, borderSubtle)
                                            }
                                        }
                                        entry.completed >= entry.total -> {
                                            // Strict percentage: 1/1 and 2/2 share the exact same solid color.
                                            cellColor = doneColor
                                            textColor = MaterialTheme.colorScheme.onPrimary
                                        }
                                        entry.completed > 0u -> {
                                            cellColor = partialColor
                                            textColor = MaterialTheme.colorScheme.onSurface
                                        }
                                        entry.missed > 0u -> {
                                            cellColor = missedColor
                                            textColor = MaterialTheme.colorScheme.onErrorContainer
                                        }
                                        else -> {
                                            // Scheduled but still pending (today or future).
                                            cellColor = upcomingColor
                                            textColor = MaterialTheme.colorScheme.onSurface
                                            cellBorder = BorderStroke(1.dp, borderSubtle)
                                        }
                                    }

                                    val highlightBorder = when {
                                        isSelected -> BorderStroke(2.dp, MaterialTheme.colorScheme.onSurface)
                                        isToday -> BorderStroke(2.dp, MaterialTheme.colorScheme.primary)
                                        else -> cellBorder
                                    }

                                    Box(
                                        modifier = Modifier
                                            .weight(1f)
                                            .aspectRatio(1f)
                                            .clip(RoundedCornerShape(8.dp))
                                            .background(cellColor)
                                            .then(
                                                if (highlightBorder != null) {
                                                    Modifier.border(highlightBorder, RoundedCornerShape(8.dp))
                                                } else {
                                                    Modifier
                                                }
                                            )
                                            .clickable { selectedDate = date },
                                        contentAlignment = Alignment.Center
                                    ) {
                                        Text(
                                            text = dayNum.toString(),
                                            style = MaterialTheme.typography.labelMedium,
                                            fontWeight = if (isToday || isSelected) FontWeight.Bold else FontWeight.Normal,
                                            color = textColor
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            item {
                FlowRow(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    LegendItem(color = doneColor, label = stringResource(R.string.calendar_legend_done), border = null)
                    LegendItem(color = partialColor, label = stringResource(R.string.calendar_legend_partial), border = null)
                    LegendItem(color = missedColor, label = stringResource(R.string.calendar_legend_missed), border = null)
                    LegendItem(color = upcomingColor, label = stringResource(R.string.calendar_legend_upcoming), border = borderSubtle)
                    LegendItem(color = noScheduleColor, label = stringResource(R.string.calendar_legend_none), border = null)
                }
            }

            item {
                Text(
                    text = selectedDate.format(dateHeaderFormatter),
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
            }

            if (selectedItems.isEmpty()) {
                item {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp)
                    ) {
                        Text(
                            text = stringResource(R.string.calendar_day_empty),
                            modifier = Modifier.padding(14.dp),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            } else {
                items(selectedItems, key = { it.occurrence.id }) { item ->
                    val localTime = runCatching {
                        timeFormatter.format(Instant.parse(item.occurrence.startUtc))
                    }.getOrElse { "" }
                    val statusLabel = when {
                        item.isDoneEarly -> stringResource(R.string.today_done_early)
                        else -> item.occurrence.status.name.lowercase().replaceFirstChar { it.uppercase() }
                    }
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(
                            containerColor = when (item.occurrence.status) {
                                OccurrenceStatus.COMPLETED -> MaterialTheme.colorScheme.primaryContainer
                                OccurrenceStatus.MISSED -> MaterialTheme.colorScheme.errorContainer
                                else -> MaterialTheme.colorScheme.surfaceVariant
                            }
                        ),
                        elevation = CardDefaults.cardElevation(defaultElevation = 0.dp)
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(14.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = item.scheduleName,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold
                                )
                                Text(
                                    text = if (localTime.isNotBlank()) "$localTime • $statusLabel" else statusLabel,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                    }
                }
            }

            item { Spacer(modifier = Modifier.height(12.dp)) }
        }
    }
}

@Composable
private fun LegendItem(color: Color, label: String, border: Color?) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp)
    ) {
        Box(
            modifier = Modifier
                .size(12.dp)
                .clip(RoundedCornerShape(3.dp))
                .background(color)
                .then(
                    if (border != null) Modifier.border(1.dp, border, RoundedCornerShape(3.dp))
                    else Modifier
                )
        )
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
    }
}
