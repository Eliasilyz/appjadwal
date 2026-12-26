package com.cadence.habits.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.core.StatsSummary
import java.time.LocalDate

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StatsScreen(repository: CoreRepository) {
    var summary by remember { mutableStateOf<StatsSummary?>(null) }

    LaunchedEffect(Unit) {
        val today = LocalDate.now()
        val start = today.minusDays(29)
        val prevEnd = start.minusDays(1)
        val prevStart = prevEnd.minusDays(29)
        summary = repository.getStats(
            periodLabel = "Last 30 days",
            startDate = start.toString(),
            endDate = today.toString(),
            prevStartDate = prevStart.toString(),
            prevEndDate = prevEnd.toString()
        ).getOrNull()
    }

    Scaffold(
        topBar = { TopAppBar(title = { Text(stringResource(R.string.stats_title)) }) }
    ) { padding ->
        val s = summary
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            if (s != null) {
                item {
                    Card(modifier = Modifier.fillMaxWidth()) {
                        Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(s.periodLabel, style = MaterialTheme.typography.labelLarge)
                            Text(
                                text = "${s.completionRatePct}%",
                                style = MaterialTheme.typography.displaySmall,
                                fontWeight = FontWeight.Bold,
                                color = MaterialTheme.colorScheme.primary
                            )
                            val sign = if (s.deltaPct >= 0) "+" else ""
                            Text(
                                text = "$sign${s.deltaPct}% ${stringResource(R.string.stats_vs_previous)}",
                                style = MaterialTheme.typography.bodySmall
                            )
                        }
                    }
                }
                item {
                    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Card(modifier = Modifier.weight(1f)) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Text(stringResource(R.string.stats_best_hour), style = MaterialTheme.typography.labelSmall)
                                Text(
                                    text = s.bestHour?.let { String.format("%02d:00", it.toInt()) } ?: "--",
                                    style = MaterialTheme.typography.titleLarge,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                        Card(modifier = Modifier.weight(1f)) {
                            Column(modifier = Modifier.padding(14.dp)) {
                                Text(stringResource(R.string.stats_best_day), style = MaterialTheme.typography.labelSmall)
                                Text(
                                    text = s.bestWeekday?.name?.lowercase()?.replaceFirstChar { it.uppercase() } ?: "--",
                                    style = MaterialTheme.typography.titleLarge,
                                    fontWeight = FontWeight.Bold
                                )
                            }
                        }
                    }
                }
                item {
                    Text(stringResource(R.string.stats_by_weekday), style = MaterialTheme.typography.titleMedium)
                }
                items(s.byWeekday) { stat ->
                    Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            Text(stat.weekday.name.lowercase().replaceFirstChar { it.uppercase() })
                            Text("${stat.ratePct}% (${stat.completed}/${stat.total})")
                        }
                        LinearProgressIndicator(
                            progress = { (stat.ratePct / 100.0).toFloat().coerceIn(0f, 1f) },
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                }
            }
        }
    }
}
