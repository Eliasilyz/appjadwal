package com.cadence.habits.ui.navigation

import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.BarChart
import androidx.compose.material.icons.filled.CalendarMonth
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.ViewList
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import com.cadence.habits.R
import com.cadence.habits.bridge.CoreRepository
import com.cadence.habits.ui.screens.CalendarScreen
import com.cadence.habits.ui.screens.DiagnosticsScreen
import com.cadence.habits.ui.screens.ScheduleDetailScreen
import com.cadence.habits.ui.screens.ScheduleEditorScreen
import com.cadence.habits.ui.screens.SettingsScreen
import com.cadence.habits.ui.screens.StatsScreen
import com.cadence.habits.ui.screens.TemplatesScreen
import com.cadence.habits.ui.screens.TodayScreen
import com.cadence.habits.ui.screens.WorkoutSessionScreen

private data class BottomTab(val route: String, val labelRes: Int, val icon: ImageVector)

@Composable
fun AppNav(
    repository: CoreRepository,
    onThemeChanged: (String, Boolean) -> Unit
) {
    val navController = rememberNavController()
    val backStack by navController.currentBackStackEntryAsState()
    val currentRoute = backStack?.destination?.route

    val tabs = listOf(
        BottomTab("today", R.string.nav_today, Icons.Default.CheckCircle),
        BottomTab("calendar", R.string.nav_calendar, Icons.Default.CalendarMonth),
        BottomTab("stats", R.string.nav_stats, Icons.Default.BarChart),
        BottomTab("templates", R.string.nav_templates, Icons.Default.ViewList),
        BottomTab("settings", R.string.nav_settings, Icons.Default.Settings)
    )

    val showBottomBar = currentRoute in tabs.map { it.route }

    Scaffold(
        bottomBar = {
            if (showBottomBar) {
                NavigationBar {
                    tabs.forEach { tab ->
                        NavigationBarItem(
                            selected = currentRoute == tab.route,
                            onClick = {
                                navController.navigate(tab.route) {
                                    popUpTo("today") { saveState = true }
                                    launchSingleTop = true
                                    restoreState = true
                                }
                            },
                            icon = { Icon(tab.icon, contentDescription = stringResource(tab.labelRes)) },
                            label = { Text(stringResource(tab.labelRes)) }
                        )
                    }
                }
            }
        }
    ) { innerPadding ->
        NavHost(
            navController = navController,
            startDestination = "today",
            modifier = Modifier.padding(bottom = innerPadding.calculateBottomPadding())
        ) {
            composable("today") {
                TodayScreen(
                    repository = repository,
                    onAddClick = { navController.navigate("editor") },
                    onItemClick = { scheduleId -> navController.navigate("detail/$scheduleId") },
                    onOpenWorkout = { occurrenceId, scheduleId ->
                        navController.navigate("workout/$occurrenceId/$scheduleId")
                    }
                )
            }
            composable("calendar") {
                CalendarScreen(repository = repository)
            }
            composable("stats") {
                StatsScreen(repository = repository)
            }
            composable("templates") {
                TemplatesScreen(
                    repository = repository,
                    onTemplateApplied = { navController.navigate("today") }
                )
            }
            composable("settings") {
                SettingsScreen(
                    repository = repository,
                    onOpenDiagnostics = { navController.navigate("diagnostics") },
                    onThemeChanged = onThemeChanged
                )
            }
            composable("diagnostics") {
                DiagnosticsScreen(
                    repository = repository,
                    onBack = { navController.popBackStack() }
                )
            }
            composable("editor") {
                ScheduleEditorScreen(
                    repository = repository,
                    scheduleId = null,
                    onDone = { navController.popBackStack() }
                )
            }
            composable(
                route = "editor/{scheduleId}",
                arguments = listOf(navArgument("scheduleId") { type = NavType.StringType })
            ) { entry ->
                ScheduleEditorScreen(
                    repository = repository,
                    scheduleId = entry.arguments?.getString("scheduleId"),
                    onDone = { navController.popBackStack() }
                )
            }
            composable(
                route = "detail/{scheduleId}",
                arguments = listOf(navArgument("scheduleId") { type = NavType.StringType })
            ) { entry ->
                val scheduleId = entry.arguments?.getString("scheduleId") ?: return@composable
                ScheduleDetailScreen(
                    repository = repository,
                    scheduleId = scheduleId,
                    onBack = { navController.popBackStack() },
                    onEdit = { navController.navigate("editor/$scheduleId") }
                )
            }
            composable(
                route = "workout/{occurrenceId}/{scheduleId}",
                arguments = listOf(
                    navArgument("occurrenceId") { type = NavType.StringType },
                    navArgument("scheduleId") { type = NavType.StringType }
                )
            ) { entry ->
                val occurrenceId = entry.arguments?.getString("occurrenceId") ?: return@composable
                val scheduleId = entry.arguments?.getString("scheduleId") ?: return@composable
                WorkoutSessionScreen(
                    repository = repository,
                    occurrenceId = occurrenceId,
                    scheduleId = scheduleId,
                    onBack = { navController.popBackStack() }
                )
            }
        }
    }
}
