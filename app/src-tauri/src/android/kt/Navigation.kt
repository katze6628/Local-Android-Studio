package {{PKG}}.navigation

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.NavigationDrawerItem
import androidx.compose.material3.rememberDrawerState
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.NavHostController
import androidx.navigation.NavType
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.navArgument
import {{PKG}}.ui.screens.*
import {{PKG}}.ui.theme.AppTokens

/** Route names of all screens. Use them with AppNavigator.open(Routes.X). */
object Routes {
{{ROUTES}}}

/** Navigation helper passed to every screen. */
class AppNavigator(private val controller: NavHostController) {
    /** Open a screen. itemId is passed to the screen (e.g. the item to edit); -1 means none/new. */
    fun open(route: String, itemId: Long = -1L) {
        controller.navigate("$route?itemId=$itemId") { launchSingleTop = true }
    }

    /** Switch to a top-level screen (like tapping it in the bottom bar). */
    fun openTop(route: String) {
        controller.navigate("$route?itemId=-1") {
            popUpTo(controller.graph.findStartDestination().id) { saveState = true }
            launchSingleTop = true
            restoreState = true
        }
    }

    /** Open a screen and clear the back stack (e.g. after signing in or out). */
    fun replaceAll(route: String) {
        controller.navigate("$route?itemId=-1") {
            popUpTo(controller.graph.id) { inclusive = true }
            launchSingleTop = true
        }
    }

    fun back() {
        controller.popBackStack()
    }

    fun canGoBack(): Boolean = controller.previousBackStackEntry != null
}

private data class BottomItem(val route: String, val label: String, val icon: ImageVector)

private val bottomItems = listOf(
{{BOTTOM}})

/** Navigation style chosen in the configuration: bottom, drawer, tabs, rail or none. */
const val NAV_STYLE = "{{NAVSTYLE}}"

/** Opens the navigation drawer (null when the app has no drawer or the screen is not a main screen). */
val LocalOpenDrawer = compositionLocalOf<(() -> Unit)?> { null }

/** The main screens shown as tabs under the top bar (only when the app uses tabs). */
class TopTabs(val items: List<Pair<String, ImageVector>>, val selected: Int, val onSelect: (Int) -> Unit)

/** Tabs for the current screen (null when the app does not use tabs or the screen is not a main screen). */
val LocalTopTabs = compositionLocalOf<TopTabs?> { null }

@Composable
fun AppRoot() {
    val controller = rememberNavController()
    val nav = remember(controller) { AppNavigator(controller) }
    val backStack by controller.currentBackStackEntryAsState()
    val current = backStack?.destination?.route?.substringBefore("?")
    val showNav = NAV_STYLE != "none" && bottomItems.any { it.route == current }
    val background = if (AppTokens.GradientBackground) {
        Modifier.background(
            Brush.verticalGradient(
                listOf(
                    MaterialTheme.colorScheme.primary.copy(alpha = 0.35f),
                    MaterialTheme.colorScheme.background,
                    MaterialTheme.colorScheme.secondary.copy(alpha = 0.30f),
                ),
            ),
        )
    } else {
        Modifier.background(MaterialTheme.colorScheme.background)
    }
    val drawerState = rememberDrawerState(DrawerValue.Closed)
    val scope = rememberCoroutineScope()
    val openDrawer: (() -> Unit)? = if (showNav && NAV_STYLE == "drawer") {
        { scope.launch { drawerState.open() }; Unit }
    } else null
    val topTabs: TopTabs? = if (showNav && NAV_STYLE == "tabs") {
        TopTabs(
            items = bottomItems.map { it.label to it.icon },
            selected = bottomItems.indexOfFirst { it.route == current }.coerceAtLeast(0),
            onSelect = { i -> nav.openTop(bottomItems[i].route) },
        )
    } else null
    ModalNavigationDrawer(
        drawerState = drawerState,
        gesturesEnabled = openDrawer != null,
        drawerContent = {
            if (NAV_STYLE == "drawer") {
                ModalDrawerSheet {
                    Spacer(Modifier.height(12.dp))
                    bottomItems.forEach { item ->
                        NavigationDrawerItem(
                            label = { Text(item.label) },
                            icon = { Icon(item.icon, contentDescription = null) },
                            selected = current == item.route,
                            onClick = {
                                scope.launch { drawerState.close() }
                                nav.openTop(item.route)
                            },
                            modifier = Modifier.padding(horizontal = 12.dp),
                        )
                    }
                }
            }
        },
    ) {
    CompositionLocalProvider(LocalOpenDrawer provides openDrawer, LocalTopTabs provides topTabs) {
    Box(modifier = Modifier.fillMaxSize().then(background)) {
        Scaffold(
            containerColor = Color.Transparent,
            bottomBar = {
                if (showNav && NAV_STYLE == "bottom") {
                    NavigationBar(
                        containerColor = MaterialTheme.colorScheme.surface.copy(alpha = AppTokens.SurfaceAlpha),
                    ) {
                        bottomItems.forEach { item ->
                            NavigationBarItem(
                                selected = current == item.route,
                                onClick = { nav.openTop(item.route) },
                                icon = { Icon(item.icon, contentDescription = item.label) },
                                label = { Text(item.label) },
                            )
                        }
                    }
                }
            },
        ) { padding ->
            Row(modifier = Modifier.fillMaxSize().padding(bottom = padding.calculateBottomPadding())) {
                if (showNav && NAV_STYLE == "rail") {
                    NavigationRail(containerColor = MaterialTheme.colorScheme.surface.copy(alpha = AppTokens.SurfaceAlpha)) {
                        bottomItems.forEach { item ->
                            NavigationRailItem(
                                selected = current == item.route,
                                onClick = { nav.openTop(item.route) },
                                icon = { Icon(item.icon, contentDescription = item.label) },
                                label = { Text(item.label) },
                            )
                        }
                    }
                }
                NavHost(
                    navController = controller,
                    startDestination = "${Routes.Start}?itemId={itemId}",
                    modifier = Modifier.weight(1f),
                ) {
{{DESTS}}                }
            }
        }
    }
    }
    }
}
