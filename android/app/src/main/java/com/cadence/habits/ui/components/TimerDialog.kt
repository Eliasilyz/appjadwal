package com.cadence.habits.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.cadence.habits.R
import kotlinx.coroutines.delay

@Composable
fun TimerDialog(
    title: String,
    initialSeconds: Int,
    onDismiss: () -> Unit,
    onComplete: (elapsedSeconds: Int) -> Unit
) {
    var remaining by remember(initialSeconds) { mutableIntStateOf(initialSeconds.coerceAtLeast(1)) }
    var running by remember { mutableStateOf(false) }

    LaunchedEffect(running, remaining) {
        if (running && remaining > 0) {
            delay(1000L)
            remaining -= 1
            if (remaining == 0) {
                running = false
            }
        }
    }

    val mins = remaining / 60
    val secs = remaining % 60
    val formatted = String.format("%02d:%02d", mins, secs)

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(text = title.ifBlank { stringResource(R.string.timer_title) }) },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text(
                    text = formatted,
                    style = MaterialTheme.typography.displayMedium,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.primary
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { running = !running }) {
                        Text(
                            text = if (running) stringResource(R.string.timer_pause)
                            else stringResource(R.string.timer_start)
                        )
                    }
                    OutlinedButton(onClick = {
                        running = false
                        remaining = initialSeconds.coerceAtLeast(1)
                    }) {
                        Text(stringResource(R.string.timer_reset))
                    }
                }
            }
        },
        confirmButton = {
            Button(onClick = { onComplete((initialSeconds - remaining).coerceAtLeast(0)) }) {
                Text(stringResource(R.string.timer_complete))
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) {
                Text(stringResource(R.string.action_cancel))
            }
        }
    )
}
