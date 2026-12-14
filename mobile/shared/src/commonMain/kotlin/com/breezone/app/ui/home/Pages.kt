package com.breezone.app.ui.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import com.breezone.app.data.Hub
import com.breezone.app.data.Installation
import com.breezone.app.data.devicesOf
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.TraitIds
import com.breezone.app.resources.Res
import com.breezone.app.resources.house_cameras
import com.breezone.app.resources.house_charging
import com.breezone.app.resources.house_climate
import com.breezone.app.resources.house_energy
import com.breezone.app.resources.house_lights
import com.breezone.app.resources.house_shutters
import com.breezone.app.resources.house_solar
import com.breezone.app.resources.house_title
import com.breezone.app.resources.house_ventilation
import com.breezone.app.resources.installation_tab_routines
import com.breezone.app.resources.installation_tab_schedules
import com.breezone.app.resources.kind_switches
import com.breezone.app.ui.screens.isPlugsDevice
import com.breezone.app.resources.tab_settings
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import org.jetbrains.compose.resources.StringResource
import org.koin.compose.koinInject

/** The devices of a server a screen of an installation shows (see [devicesOf]). */
@Composable
fun installationDevices(serverId: String, installationId: Long?): ServerDevices {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    val all by hub.devices.collectAsState()
    return remember(servers, all, serverId, installationId) { servers.devicesOf(all, serverId, installationId) }
}

/** What decides which pages an installation has: its zones, and the devices of its server's modules. */
data class PageContext(
    val installation: Installation?,
    val devices: ServerDevices,
)

/**
 * A page of the app, as an entry of the bottom bar. Each keeps its own screen; the bar shows those
 * the installation has, in this order.
 */
enum class AppPage(
    val label: StringResource,
    val icon: ImageVector,
    /** Whether the installation has this page (the home and the settings always). */
    val shown: (PageContext) -> Boolean,
) {
    Home(Res.string.house_title, FzIcons.House, { true }),
    Climate(Res.string.house_climate, FzIcons.Thermometer, { it.installation?.airzone == true || it.has(TraitIds.CLIMATE) || it.has(TraitIds.HEATER) }),
    Energy(Res.string.house_energy, FzIcons.Zap, { it.devices.modules.any { d -> d.role != null } || it.devices.linkyGrid }),
    Solar(Res.string.house_solar, FzIcons.SolarPanel, { it.has(TraitIds.INVERTER) || it.has(TraitIds.FORECAST) }),
    Charging(Res.string.house_charging, FzIcons.PlugZap, { it.has(TraitIds.CHARGER) }),
    Lights(Res.string.house_lights, FzIcons.Lightbulb, { it.has(TraitIds.LIGHT) || it.devices.modules.any { d -> d.isLampPlug } }),
    Shutters(Res.string.house_shutters, FzIcons.Blinds, { it.has(TraitIds.COVER) }),
    Plugs(Res.string.kind_switches, FzIcons.Power, { ctx -> ctx.devices.modules.any { isPlugsDevice(it) } }),
    Ventilation(Res.string.house_ventilation, FzIcons.Fan, { it.has(TraitIds.VENTILATION_UNIT) || it.has(TraitIds.VENTILATION_ROOM) }),
    Cameras(Res.string.house_cameras, FzIcons.Cctv, { it.has(TraitIds.CAMERA) }),
    Routines(Res.string.installation_tab_routines, FzIcons.Sparkles, { it.installation != null }),
    Schedules(Res.string.installation_tab_schedules, FzIcons.CalendarClock, { it.installation != null }),
    Settings(Res.string.tab_settings, FzIcons.Settings, { true }),
    ;

    companion object {
        fun of(ctx: PageContext) = entries.filter { it.shown(ctx) }
    }
}

private fun PageContext.has(trait: String) = devices.withTrait(trait).isNotEmpty()

/** The accent of a page, as its tile on the home shows it. */
@Composable
fun AppPage.color(): Color = when (this) {
    AppPage.Climate -> Fz.colors.heat
    AppPage.Energy, AppPage.Solar -> Fz.colors.warning
    AppPage.Lights -> Fz.colors.light
    AppPage.Shutters -> Fz.colors.shutter
    AppPage.Plugs -> Fz.colors.warning
    AppPage.Ventilation -> Fz.colors.air
    else -> androidx.compose.material3.MaterialTheme.colorScheme.primary
}
