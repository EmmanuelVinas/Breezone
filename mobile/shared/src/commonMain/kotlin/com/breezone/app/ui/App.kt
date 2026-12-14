package com.breezone.app.ui

import com.breezone.app.data.devicesOf
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.getString
import com.breezone.app.resources.demo_label
import com.breezone.app.data.Onboarding
import com.breezone.app.ui.screens.WelcomeScreen
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.navigation.NavDestination
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import com.breezone.app.data.CameraState
import com.breezone.app.data.CurrentInstallation
import com.breezone.app.data.DeviceView
import com.breezone.app.data.Hub
import com.breezone.app.data.ServerState
import com.breezone.app.data.Appearance
import com.breezone.app.data.Telemetry
import com.breezone.app.ui.theme.isDark
import com.breezone.app.data.installation
import com.breezone.app.data.zoneRef
import com.breezone.app.resources.Res
import com.breezone.app.resources.privacy_ask_accept
import com.breezone.app.resources.privacy_ask_refuse
import com.breezone.app.resources.privacy_ask_text
import com.breezone.app.resources.privacy_ask_title
import com.breezone.app.resources.tab_installations
import com.breezone.app.ui.home.AppPage
import com.breezone.app.ui.home.ModulePageScreen
import com.breezone.app.ui.home.uiIcon
import com.breezone.app.ui.home.DeviceKind
import com.breezone.app.ui.home.HomeBoard
import com.breezone.app.ui.home.HomeNav
import com.breezone.app.ui.home.PageContext
import com.breezone.app.ui.home.deviceKind
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.AddServerScreen
import com.breezone.app.data.ConnectLinks
import kotlinx.coroutines.flow.filterNotNull
import com.breezone.app.ui.screens.CameraLiveScreen
import com.breezone.app.ui.screens.CamerasScreen
import com.breezone.app.ui.screens.ChargeProfilesScreen
import com.breezone.app.ui.screens.ChargingScreen
import com.breezone.app.ui.screens.EnergyScreen
import com.breezone.app.ui.screens.LicensesScreen
import com.breezone.app.data.TraitIds
import com.breezone.app.ui.screens.HeaterRoomScreen
import com.breezone.app.ui.screens.HomeScreen
import com.breezone.app.ui.screens.heaterRoomKey
import com.breezone.app.ui.screens.InstallationScreen
import com.breezone.app.ui.screens.LightScreen
import com.breezone.app.ui.screens.LightsScreen
import com.breezone.app.ui.screens.SettingsScreen
import com.breezone.app.ui.screens.ShutterScreen
import com.breezone.app.ui.screens.ShuttersScreen
import com.breezone.app.ui.screens.PlugScreen
import com.breezone.app.ui.screens.PlugsScreen
import com.breezone.app.ui.screens.SolarScreen
import com.breezone.app.ui.screens.VentilationRoomScreen
import com.breezone.app.ui.screens.VentilationScreen
import com.breezone.app.ui.screens.ZoneScreen
import com.breezone.app.ui.theme.BreezoneTheme
import com.breezone.app.ui.theme.Fz
import kotlinx.serialization.Serializable
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** The list of the installations, to choose the one the app shows. */
@Serializable object HomeRoute
@Serializable object SettingsRoute
@Serializable object LicensesRoute
@Serializable object WelcomeRoute
@Serializable data class AddServerRoute(val reauthServerId: String? = null, val url: String? = null, val username: String? = null)
@Serializable data class HouseRoute(val serverId: String, val installationId: Long)
@Serializable data class InstallationRoute(val serverId: String, val installationId: Long)
@Serializable data class RoutinesRoute(val serverId: String, val installationId: Long)
@Serializable data class SchedulesRoute(val serverId: String, val installationId: Long)
@Serializable data class LightsRoute(val serverId: String)
@Serializable data class EnergyRoute(val serverId: String)
@Serializable data class SolarRoute(val serverId: String)
@Serializable data class ChargingRoute(val serverId: String)
@Serializable data class ChargeProfilesRoute(val serverId: String)
@Serializable data class LightRoute(val serverId: String, val deviceId: Long)
@Serializable data class ShuttersRoute(val serverId: String)
@Serializable data class PlugsRoute(val serverId: String)
@Serializable data class ShutterRoute(val serverId: String, val deviceId: Long)
@Serializable data class PlugRoute(val serverId: String, val deviceId: Long)
@Serializable data class VentilationRoute(val serverId: String)
@Serializable data class VentilationRoomRoute(val serverId: String, val deviceId: Long)
@Serializable data class CamerasRoute(val serverId: String)
@Serializable data class CameraLiveRoute(val serverId: String, val deviceId: Long)
@Serializable data class ModulePageRoute(val serverId: String, val installationId: Long, val module: String, val page: String)
@Serializable data class HeaterRoomRoute(val serverId: String, val key: String)
@Serializable data class ZoneRoute(val serverId: String, val installationId: Long, val systemId: Long, val zoneId: Long)

/** The screen of a page of the bar, for the installation shown. */
internal fun AppPage.route(c: CurrentInstallation): Any = when (this) {
    AppPage.Home -> HouseRoute(c.serverId, c.installationId)
    AppPage.Climate -> InstallationRoute(c.serverId, c.installationId)
    AppPage.Routines -> RoutinesRoute(c.serverId, c.installationId)
    AppPage.Schedules -> SchedulesRoute(c.serverId, c.installationId)
    AppPage.Energy -> EnergyRoute(c.serverId)
    AppPage.Solar -> SolarRoute(c.serverId)
    AppPage.Charging -> ChargingRoute(c.serverId)
    AppPage.Lights -> LightsRoute(c.serverId)
    AppPage.Shutters -> ShuttersRoute(c.serverId)
    AppPage.Plugs -> PlugsRoute(c.serverId)
    AppPage.Ventilation -> VentilationRoute(c.serverId)
    AppPage.Cameras -> CamerasRoute(c.serverId)
    AppPage.Settings -> SettingsRoute
}

/** `com.breezone.app.ui.HouseRoute/{serverId}/…` → `House`: the route without its arguments. */
private fun screenName(destination: NavDestination): String? =
    destination.route?.substringBefore('/')?.substringBefore('?')?.substringAfterLast('.')?.removeSuffix("Route")

/** Asked once: usage statistics are only sent once accepted (crash reports are on by default). */
@Composable
private fun UsageQuestion(telemetry: Telemetry) {
    AlertDialog(
        onDismissRequest = {},
        title = { Text(stringResource(Res.string.privacy_ask_title)) },
        text = { Text(stringResource(Res.string.privacy_ask_text)) },
        confirmButton = { TextButton(onClick = { telemetry.setUsage(true) }) { Text(stringResource(Res.string.privacy_ask_accept)) } },
        dismissButton = { TextButton(onClick = { telemetry.setUsage(false) }) { Text(stringResource(Res.string.privacy_ask_refuse)) } },
    )
}

/** An entry of the bottom bar: its words from the app's resources, or those of a module's page. */
private data class BarItem(val route: Any, val label: StringResource?, val icon: ImageVector, val text: String? = null)

@Composable
fun App() {
    val appearance = koinInject<Appearance>()
    val theme by appearance.theme.collectAsState()
    val mode by appearance.mode.collectAsState()
    BreezoneTheme(theme, dark = mode.isDark()) {
        val hub = koinInject<Hub>()
        val onboarding = koinInject<Onboarding>()
        val servers by hub.servers.collectAsState()
        val devices by hub.devices.collectAsState()
        val current by hub.current.collectAsState()
        val snackbar = remember { SnackbarHostState() }
        LaunchedEffect(Unit) { hub.messages.collect { snackbar.showSnackbar(it) } }
        LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { hub.refresh() }
        InstallationNavigation(current) { nav ->
            val backStack by nav.currentBackStackEntryAsState()
            val destination = backStack?.destination
            // Computed once per installation: the saved servers are loaded synchronously by the Hub.
            val start: Any = remember { startRoute(servers, current, onboarding.welcomed.value) }

            // The pages of the installation shown; without one, its list and the settings.
            val items = current?.let { c ->
                val inst = servers.installation(c.serverId, c.installationId)
                val ctx = PageContext(inst, servers.devicesOf(devices, c.serverId, c.installationId))
                val pages = AppPage.of(ctx).map { BarItem(it.route(c), it.label, it.icon) }
                // The pages of the modules go before the settings, the last entry.
                val fromModules = ctx.devices.pages.map { p ->
                    BarItem(ModulePageRoute(c.serverId, c.installationId, p.module, p.id), null, uiIcon(p.icon), p.label.text())
                }
                pages.dropLast(1) + fromModules + pages.takeLast(1)
            } ?: listOf(BarItem(HomeRoute, Res.string.tab_installations, FzIcons.House), BarItem(SettingsRoute, AppPage.Settings.label, AppPage.Settings.icon))
            val onRoot = items.any { destination?.hasRoute(it.route::class) == true } && !(current != null && destination?.hasRoute<HomeRoute>() == true)

            LaunchedEffect(nav) {
                ConnectLinks.pending.filterNotNull().collect { link ->
                    ConnectLinks.consume()
                    nav.navigate(AddServerRoute(url = link.url, username = link.username)) { launchSingleTop = true }
                }
            }
            val telemetry = koinInject<Telemetry>()
            val usage by telemetry.usage.collectAsState()
            LaunchedEffect(nav) {
                nav.currentBackStackEntryFlow.collect { entry ->
                    val name = screenName(entry.destination) ?: return@collect
                    val page = if (entry.destination.hasRoute<ModulePageRoute>()) entry.toRoute<ModulePageRoute>() else null
                    telemetry.screen(name, page?.let { mapOf("module" to it.module, "page" to it.page) }.orEmpty())
                }
            }
            if (telemetry.active && usage == null) UsageQuestion(telemetry)

            val choose: (String, Long) -> Unit = { serverId, id ->
                hub.select(serverId, id)
                nav.navigate(HouseRoute(serverId, id)) {
                    popUpTo(0) { inclusive = true }
                    launchSingleTop = true
                }
            }
            val openDevice: (String, DeviceView) -> Unit = { serverId, d ->
                val c = current
                when (d.deviceKind) {
                    DeviceKind.Light -> nav.navigate(LightRoute(serverId, d.id))
                    DeviceKind.Shutter, DeviceKind.Window, DeviceKind.Door -> nav.navigate(ShutterRoute(serverId, d.id))
                    DeviceKind.Switch -> nav.navigate(PlugRoute(serverId, d.id))
                    DeviceKind.RoomAir -> nav.navigate(VentilationRoomRoute(serverId, d.id))
                    DeviceKind.Camera -> if (d.stateAs(CameraState.serializer())?.live == true) nav.navigate(CameraLiveRoute(serverId, d.id)) else c?.let { switchTo(nav, AppPage.Cameras.route(it)) }
                    DeviceKind.Climate -> if (d.has(TraitIds.HEATER)) nav.navigate(HeaterRoomRoute(serverId, heaterRoomKey(d))) else d.zoneRef()?.let { (sys, zone) -> d.installationId?.let { nav.navigate(ZoneRoute(serverId, it, sys, zone)) } }
                    else -> d.deviceKind.page?.let { page -> if (c != null) switchTo(nav, page.route(c)) }
                }
            }

            // What the cards of a page open: a page of the bar, a device, a zone, the charging profiles.
            val homeNav: (String) -> HomeNav = { serverId ->
                HomeNav(
                    openPage = { page -> current?.let { switchTo(nav, page.route(it)) } },
                    openDevice = { d -> openDevice(serverId, d) },
                    openZone = { z -> nav.navigate(ZoneRoute(serverId, z.installationId, z.systemId, z.zoneId)) },
                    openChargeProfiles = { nav.navigate(ChargeProfilesRoute(serverId)) },
                )
            }
            // The installation whose layouts the pages of a server keep: the one shown, if it is this server's.
            val layoutOf: (String) -> Long? = { serverId -> current?.takeIf { it.serverId == serverId }?.installationId }

            Scaffold(
                snackbarHost = { SnackbarHost(snackbar) },
                bottomBar = { if (onRoot) PageBar(nav, destination, items) },
            ) { padding ->
                NavHost(
                    navController = nav,
                    startDestination = start,
                    modifier = (if (onRoot) PaddingValues(bottom = padding.calculateBottomPadding()) else PaddingValues(0.dp))
                        .let { bar -> Modifier.padding(bar).consumeWindowInsets(bar) },
                ) {
                    composable<HomeRoute> {
                        HomeScreen(
                            onOpenInstallation = choose,
                            onReauth = { nav.navigate(AddServerRoute(it)) },
                            onAddServer = { nav.navigate(AddServerRoute()) },
                            onBack = if (current != null && nav.previousBackStackEntry != null) ({ nav.popBackStack() }) else null,
                        )
                    }
                    composable<HouseRoute> { entry ->
                        val r = entry.toRoute<HouseRoute>()
                        HomeBoard(
                            serverId = r.serverId,
                            installationId = r.installationId,
                            nav = homeNav(r.serverId),
                            onInstallations = { nav.navigate(HomeRoute) },
                        )
                    }
                    composable<InstallationRoute> { entry ->
                        val r = entry.toRoute<InstallationRoute>()
                        InstallationScreen(r.serverId, r.installationId, section = 0, onBack = null, nav = homeNav(r.serverId))
                    }
                    composable<RoutinesRoute> { entry ->
                        val r = entry.toRoute<RoutinesRoute>()
                        InstallationScreen(r.serverId, r.installationId, section = 1, onBack = null, nav = homeNav(r.serverId))
                    }
                    composable<SchedulesRoute> { entry ->
                        val r = entry.toRoute<SchedulesRoute>()
                        InstallationScreen(r.serverId, r.installationId, section = 2, onBack = null, nav = homeNav(r.serverId))
                    }
                    composable<EnergyRoute> { entry ->
                        val id = entry.toRoute<EnergyRoute>().serverId
                        EnergyScreen(id, layoutOf(id), homeNav(id))
                    }
                    composable<SolarRoute> { entry ->
                        val id = entry.toRoute<SolarRoute>().serverId
                        SolarScreen(id, layoutOf(id), homeNav(id))
                    }
                    composable<ChargingRoute> { entry ->
                        val id = entry.toRoute<ChargingRoute>().serverId
                        ChargingScreen(id, layoutOf(id), homeNav(id))
                    }
                    composable<ChargeProfilesRoute> { entry ->
                        ChargeProfilesScreen(entry.toRoute<ChargeProfilesRoute>().serverId, onBack = { nav.popBackStack() })
                    }
                    composable<LightsRoute> { entry ->
                        val r = entry.toRoute<LightsRoute>()
                        LightsScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<LightRoute> { entry ->
                        val r = entry.toRoute<LightRoute>()
                        LightScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<ShuttersRoute> { entry ->
                        val r = entry.toRoute<ShuttersRoute>()
                        ShuttersScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<PlugsRoute> { entry ->
                        val r = entry.toRoute<PlugsRoute>()
                        PlugsScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<PlugRoute> { entry ->
                        val r = entry.toRoute<PlugRoute>()
                        PlugScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<ShutterRoute> { entry ->
                        val r = entry.toRoute<ShutterRoute>()
                        ShutterScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<ModulePageRoute> { entry ->
                        val r = entry.toRoute<ModulePageRoute>()
                        ModulePageScreen(r.serverId, r.installationId, r.module, r.page, homeNav(r.serverId))
                    }
                    composable<VentilationRoute> { entry ->
                        val r = entry.toRoute<VentilationRoute>()
                        VentilationScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<VentilationRoomRoute> { entry ->
                        val r = entry.toRoute<VentilationRoomRoute>()
                        VentilationRoomScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<CamerasRoute> { entry ->
                        val r = entry.toRoute<CamerasRoute>()
                        CamerasScreen(r.serverId, layoutOf(r.serverId), onLive = { nav.navigate(CameraLiveRoute(r.serverId, it)) })
                    }
                    composable<CameraLiveRoute> { entry ->
                        val r = entry.toRoute<CameraLiveRoute>()
                        CameraLiveScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<HeaterRoomRoute> { entry ->
                        val r = entry.toRoute<HeaterRoomRoute>()
                        HeaterRoomScreen(r.serverId, r.key, onBack = { nav.popBackStack() })
                    }
                    composable<ZoneRoute> { entry ->
                        val r = entry.toRoute<ZoneRoute>()
                        ZoneScreen(r.serverId, r.installationId, r.systemId, r.zoneId, onBack = { nav.popBackStack() })
                    }
                    composable<SettingsRoute> {
                        SettingsScreen(
                            onAddServer = { nav.navigate(AddServerRoute()) },
                            onReauth = { nav.navigate(AddServerRoute(it)) },
                            onLicenses = { nav.navigate(LicensesRoute) },
                        )
                    }
                    composable<LicensesRoute> { LicensesScreen(onBack = { nav.popBackStack() }) }
                    composable<WelcomeRoute> {
                        val scope = rememberCoroutineScope()
                        WelcomeScreen(
                            onConnect = {
                                onboarding.welcome()
                                nav.navigate(AddServerRoute())
                            },
                            onDemo = {
                                onboarding.welcome()
                                scope.launch {
                                    hub.startDemo(getString(Res.string.demo_label))
                                    nav.navigate(HomeRoute) {
                                        popUpTo(0) { inclusive = true }
                                        launchSingleTop = true
                                    }
                                }
                            },
                        )
                    }
                    composable<AddServerRoute> { entry ->
                        val r = entry.toRoute<AddServerRoute>()
                        AddServerScreen(
                            reauthServerId = r.reauthServerId,
                            linkUrl = r.url,
                            linkUsername = r.username,
                            canGoBack = servers.isNotEmpty() || nav.previousBackStackEntry != null,
                            onBack = { nav.popBackStack() },
                            onDone = {
                                nav.navigate(HomeRoute) {
                                    popUpTo(0) { inclusive = true }
                                    launchSingleTop = true
                                }
                            },
                        )
                    }
                }
            }
        }
    }
}

/** Where the app opens: the home of the installation shown, else the list of the installations. */
internal fun startRoute(servers: List<ServerState>, current: CurrentInstallation?, welcomed: Boolean = true): Any = when {
    servers.isEmpty() -> if (welcomed) AddServerRoute() else WelcomeRoute
    current != null && servers.any { it.account.id == current.serverId } -> HouseRoute(current.serverId, current.installationId)
    else -> HomeRoute
}

/**
 * A navigation of its own for each installation: the pages of the one left, and the state they
 * saved (see [switchTo]), cannot show for the one chosen.
 */
@Composable
internal fun InstallationNavigation(current: CurrentInstallation?, content: @Composable (NavHostController) -> Unit) {
    key(current) { content(rememberNavController()) }
}

/**
 * Goes to a page of the bar: the home stays at the root, and each page keeps where it was (its
 * scroll, an open detail) when it is left and found again.
 */
internal fun switchTo(nav: NavHostController, route: Any) {
    // The root is the home of the installation, or the list of the installations before one is chosen.
    val home = runCatching { nav.getBackStackEntry<HouseRoute>() }.isSuccess
    nav.navigate(route) {
        if (home) popUpTo<HouseRoute> { saveState = true } else popUpTo<HomeRoute> { saveState = true }
        launchSingleTop = true
        restoreState = true
    }
}

/**
 * The bottom bar: every page of the installation, in a row that scrolls sideways when they do not
 * all fit, the one shown highlighted.
 */
@Composable
private fun PageBar(nav: NavHostController, destination: NavDestination?, items: List<BarItem>) {
    val scroll = rememberScrollState()
    Surface(Modifier.fillMaxWidth(), color = MaterialTheme.colorScheme.surfaceContainer) {
        // As wide as the screen at least: the entries share it when they all fit, else scroll.
        BoxWithConstraints(Modifier.windowInsetsPadding(WindowInsets.navigationBars)) {
        Row(
            Modifier
                .horizontalScroll(scroll)
                .widthIn(min = maxWidth)
                .padding(horizontal = 8.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceAround,
        ) {
            items.forEach { item ->
                // The pages of the modules share a route: told apart by its arguments.
                val selected = when (val route = item.route) {
                    is ModulePageRoute -> destination?.hasRoute<ModulePageRoute>() == true &&
                        runCatching { nav.currentBackStackEntry?.toRoute<ModulePageRoute>() }.getOrNull() == route
                    else -> destination?.hasRoute(route::class) == true
                }
                val color = if (selected) MaterialTheme.colorScheme.primary else Fz.colors.muted
                Column(
                    Modifier
                        .widthIn(min = 68.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .clickable(role = Role.Tab) { if (!selected) switchTo(nav, item.route) }
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Row(
                        Modifier
                            .clip(RoundedCornerShape(16.dp))
                            .background(if (selected) MaterialTheme.colorScheme.primary.copy(alpha = 0.18f) else MaterialTheme.colorScheme.surfaceContainer)
                            .padding(horizontal = 16.dp, vertical = 4.dp),
                    ) {
                        Icon(item.icon, null, Modifier.size(22.dp), tint = color)
                    }
                    Text(item.text ?: item.label?.let { stringResource(it) }.orEmpty(), fontSize = 12.sp, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 4.dp))
                }
            }
        }
        }
    }
}
