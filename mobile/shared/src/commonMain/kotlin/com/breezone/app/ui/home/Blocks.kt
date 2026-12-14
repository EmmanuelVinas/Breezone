package com.breezone.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.BlockSize
import com.breezone.app.data.BlockTypes
import com.breezone.app.data.ChargerShown
import com.breezone.app.data.CommandStatus
import com.breezone.app.data.CoverPositionState
import com.breezone.app.data.DashboardBlock
import com.breezone.app.data.DayColor
import com.breezone.app.data.PriceView
import com.breezone.app.data.DeviceHistory
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyDay
import com.breezone.app.data.EnergyLive
import com.breezone.app.data.EnergyPowerState
import com.breezone.app.data.EvChargerState
import com.breezone.app.data.Hub
import com.breezone.app.data.Installation
import com.breezone.app.data.LightState
import com.breezone.app.data.Presence
import com.breezone.app.data.Room
import com.breezone.app.data.Routine
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.TraitIds
import com.breezone.app.data.VentilationRoomState
import com.breezone.app.data.WeatherView
import com.breezone.app.data.Zone
import com.breezone.app.data.ZoneCommand
import com.breezone.app.data.commandKey
import com.breezone.app.data.shown
import com.breezone.app.data.shownOnCards
import com.breezone.app.resources.*
import com.breezone.app.ui.components.DeviceGroupCard
import com.breezone.app.ui.components.LinesChart
import com.breezone.app.ui.components.TimeSeries
import com.breezone.app.ui.screens.LightPanel
import com.breezone.app.ui.components.Sparkline
import com.breezone.app.ui.components.TypeTile
import com.breezone.app.ui.components.WeatherCard
import com.breezone.app.ui.components.ZoneCard
import com.breezone.app.ui.decimalSeparator
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.groupZones
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.Caption
import com.breezone.app.ui.screens.EnergyNowCard
import com.breezone.app.ui.screens.EnergyTodayCard
import com.breezone.app.ui.screens.EnergyUsesCard
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.SectionCard
import com.breezone.app.ui.screens.chargerLabel
import com.breezone.app.ui.screens.formatEnergy
import com.breezone.app.ui.screens.formatPower
import com.breezone.app.ui.screens.hasUses
import com.breezone.app.ui.screens.AirQualitySection
import com.breezone.app.ui.screens.ChargerHero
import com.breezone.app.ui.screens.ChargerPowerCard
import com.breezone.app.ui.screens.InverterCard
import com.breezone.app.ui.screens.SolarForecastCard
import com.breezone.app.ui.screens.SolarNowCard
import com.breezone.app.ui.screens.rememberSolarForecast
import com.breezone.app.ui.screens.VentilationHouseCard
import com.breezone.app.ui.screens.ChargerPanel
import com.breezone.app.ui.screens.ClimateDevicesBlock
import com.breezone.app.ui.screens.HeatersBlock
import com.breezone.app.ui.screens.ClimateGroupCard
import com.breezone.app.ui.screens.climateGroupName
import com.breezone.app.ui.screens.EnergyHistoryCard
import com.breezone.app.ui.screens.LightRoomCard
import com.breezone.app.ui.screens.LightScenesRow
import com.breezone.app.ui.screens.ShutterRoomCard
import com.breezone.app.ui.screens.PlugButtonsCard
import com.breezone.app.ui.screens.FavoritesCard
import com.breezone.app.ui.screens.PlugRemotesCard
import com.breezone.app.ui.screens.PlugFansCard
import com.breezone.app.ui.screens.PlugVacuumsCard
import com.breezone.app.ui.screens.PlugRoomCard
import com.breezone.app.ui.screens.PlugSummaryCard
import com.breezone.app.ui.screens.isPlug
import com.breezone.app.ui.screens.isOn
import com.breezone.app.ui.screens.ValvesCard
import com.breezone.app.ui.screens.ZoneHistorySection
import com.breezone.app.ui.screens.ventilationLevel
import com.breezone.app.ui.theme.Fz
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.lerp
import com.breezone.app.ui.clock
import com.breezone.app.ui.nowSeconds
import kotlinx.coroutines.delay
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.getPluralString
import org.jetbrains.compose.resources.getString
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import kotlin.math.roundToInt

/** Where a card leads: a page of the bar, a device's own screen, a zone. */
class HomeNav(
    val openPage: (AppPage) -> Unit,
    val openDevice: (DeviceView) -> Unit,
    val openZone: (Zone) -> Unit,
    /** The charging profiles (the charger of the charging page manages them). */
    val openChargeProfiles: (() -> Unit)? = null,
)

/** What the cards of an installation read: read once for the whole home, shared by its cards. */
data class HomeContext(
    val hub: Hub,
    val serverId: String,
    val installation: Installation?,
    /** The devices of this installation: its zones, and the modules' when they go with it. */
    val devices: List<DeviceView>,
    val rooms: List<Room>,
    val server: ServerDevices,
    val pages: List<AppPage>,
    val live: EnergyLive?,
    val day: EnergyDay?,
    val weather: WeatherView?,
    val routines: List<Routine>?,
    val deviceStatus: Map<String, CommandStatus>,
    val commandStatus: Map<String, CommandStatus>,
    val nav: HomeNav,
)

/** An energy flow of the home: its name, its icon, its colour. */
enum class EnergyFlow(val id: String, val label: StringResource, val icon: ImageVector) {
    Solar("solar", Res.string.energy_solar, FzIcons.Sun),
    Home("home", Res.string.energy_home, FzIcons.House),
    Battery("battery", Res.string.energy_battery, FzIcons.BatteryMedium),
    Grid("grid", Res.string.energy_grid, FzIcons.Zap),
    ;

    companion object {
        fun of(id: String?) = entries.firstOrNull { it.id == id }
    }
}

/**
 * A kind of card: its name and icon in the list of cards to add, the size it starts with, and
 * whether it needs a choice (a room, a device…) before it is added. What it shows is [BlockContent].
 */
enum class BlockKind(
    val type: String,
    val label: StringResource,
    val icon: ImageVector,
    val size: BlockSize,
    val choice: BlockChoice = BlockChoice.None,
) {
    Pages(BlockTypes.PAGES, Res.string.block_pages, FzIcons.LayoutGrid, BlockSize.Full, BlockChoice.Pages),
    Weather(BlockTypes.WEATHER, Res.string.block_weather, FzIcons.CloudSun, BlockSize.Full),
    Presence(BlockTypes.PRESENCE, Res.string.block_presence, FzIcons.Users, BlockSize.Full),
    Energy(BlockTypes.ENERGY, Res.string.block_energy, FzIcons.Zap, BlockSize.Half, BlockChoice.Flow),
    EnergyNow(BlockTypes.ENERGY_FLOW, Res.string.block_energy_now, FzIcons.Activity, BlockSize.Full),
    EnergyToday(BlockTypes.ENERGY_CURVE, Res.string.block_energy_today, FzIcons.ChartLine, BlockSize.Full),
    EnergyUses(BlockTypes.ENERGY_BREAKDOWN, Res.string.block_energy_uses, FzIcons.PlugZap, BlockSize.Full),
    Zones(BlockTypes.ZONES, Res.string.block_zones, FzIcons.Thermometer, BlockSize.Full, BlockChoice.ZoneGroup),
    Room(BlockTypes.GROUP, Res.string.block_room, FzIcons.House, BlockSize.Full, BlockChoice.Room),
    Kind(BlockTypes.GROUP, Res.string.block_kind, FzIcons.Box, BlockSize.Full, BlockChoice.Kind),
    Device(BlockTypes.DEVICE, Res.string.block_device, FzIcons.Power, BlockSize.Full, BlockChoice.Device),
    Chart(BlockTypes.CHART, Res.string.block_chart, FzIcons.ChartLine, BlockSize.Full, BlockChoice.Chart),
    Scenes(BlockTypes.SCENES, Res.string.block_scenes, FzIcons.Sparkles, BlockSize.Full),
    ZoneHistory(BlockTypes.ZONE_HISTORY, Res.string.block_zone_history, FzIcons.ChartLine, BlockSize.Full, BlockChoice.Zone),
    AirQuality(BlockTypes.AIR_QUALITY, Res.string.block_air_quality, FzIcons.Wind, BlockSize.Full, BlockChoice.Zone),
    Charger(BlockTypes.CHARGER, Res.string.block_charger, FzIcons.PlugZap, BlockSize.Full),
    ChargerCurve(BlockTypes.CHARGER_CURVE, Res.string.block_charger_curve, FzIcons.ChartLine, BlockSize.Full),
    SolarToday(BlockTypes.SOLAR_TODAY, Res.string.block_solar_today, FzIcons.Sun, BlockSize.Full),
    SolarPanels(BlockTypes.SOLAR_PANELS, Res.string.block_solar_panels, FzIcons.SolarPanel, BlockSize.Full),
    SolarForecast(BlockTypes.SOLAR_FORECAST, Res.string.block_solar_forecast, FzIcons.CloudSun, BlockSize.Full),
    VentilationHouse(BlockTypes.VENTILATION_HOUSE, Res.string.block_ventilation_house, FzIcons.Fan, BlockSize.Full),
    VentilationRooms(BlockTypes.VENTILATION_ROOMS, Res.string.block_ventilation_rooms, FzIcons.ChartLine, BlockSize.Full, BlockChoice.Measure),
    LightPanel(BlockTypes.LIGHT_PANEL, Res.string.block_light_panel, FzIcons.Lightbulb, BlockSize.Full, BlockChoice.Light),
    PriceNow(BlockTypes.PRICE_NOW, Res.string.block_price_now, FzIcons.Euro, BlockSize.Half),
    PriceToday(BlockTypes.PRICE, Res.string.block_price_today, FzIcons.Euro, BlockSize.Full),
    Spacer(BlockTypes.SPACER, Res.string.block_spacer, FzIcons.Square, BlockSize.Half),
    EnergyKpis(BlockTypes.ENERGY_KPIS, Res.string.block_energy_kpis, FzIcons.Activity, BlockSize.Full),
    EnergyDays(BlockTypes.ENERGY_BARS, Res.string.block_energy_days, FzIcons.ChartLine, BlockSize.Full),
    EnergyMeasures(BlockTypes.ENERGY_MEASURES, Res.string.block_energy_measures, FzIcons.PlugZap, BlockSize.Full),
    EnergySurplus(BlockTypes.ENERGY_SURPLUS, Res.string.block_energy_surplus, FzIcons.Sun, BlockSize.Full),
    Linky(BlockTypes.LINKY, Res.string.block_linky, FzIcons.Zap, BlockSize.Full),
    SolarDays(BlockTypes.SOLAR_DAYS, Res.string.block_solar_days, FzIcons.Sun, BlockSize.Full),
    LightScenes(BlockTypes.LIGHT_SCENES, Res.string.block_light_scenes, FzIcons.Palette, BlockSize.Full),
    LightRoom(BlockTypes.LIGHT_ROOM, Res.string.block_light_room, FzIcons.Lightbulb, BlockSize.Full, BlockChoice.Room),
    ShutterRoom(BlockTypes.SHUTTER_ROOM, Res.string.block_shutter_room, FzIcons.Blinds, BlockSize.Full, BlockChoice.Room),
    Favorites(BlockTypes.FAVORITES, Res.string.block_favorites, FzIcons.Star, BlockSize.Full),
    PlugSummary(BlockTypes.PLUG_SUMMARY, Res.string.block_plug_summary, FzIcons.Power, BlockSize.Full),
    PlugRoom(BlockTypes.PLUG_ROOM, Res.string.block_plug_room, FzIcons.Power, BlockSize.Full, BlockChoice.Room),
    PlugButtons(BlockTypes.PLUG_BUTTONS, Res.string.block_plug_buttons, FzIcons.Gamepad2, BlockSize.Full),
    PlugRemotes(BlockTypes.PLUG_REMOTES, Res.string.block_plug_remotes, FzIcons.Gamepad2, BlockSize.Full),
    PlugVacuums(BlockTypes.PLUG_VACUUMS, Res.string.block_plug_vacuums, FzIcons.Gamepad2, BlockSize.Full),
    PlugFans(BlockTypes.PLUG_FANS, Res.string.block_plug_fans, FzIcons.Fan, BlockSize.Full),
    VentilationValves(BlockTypes.VENTILATION_VALVES, Res.string.block_ventilation_valves, FzIcons.Fan, BlockSize.Full),
    ClimateZones(BlockTypes.CLIMATE_ZONES, Res.string.block_climate_zones, FzIcons.Thermometer, BlockSize.Full, BlockChoice.ZoneGroup),
    ClimateDevices(BlockTypes.CLIMATE_DEVICES, Res.string.block_climate_devices, FzIcons.Flame, BlockSize.Full),
    ClimateHeaters(BlockTypes.CLIMATE_HEATERS, Res.string.block_climate_heaters, FzIcons.Heater, BlockSize.Full),
    ChargerPage(BlockTypes.CHARGER_PAGE, Res.string.block_charger_page, FzIcons.PlugZap, BlockSize.Full),
    ;

    /** Worth offering for this home: an energy card needs a measure, a zone card zones… */
    fun offered(ctx: HomeContext): Boolean = when (this) {
        Energy, EnergyNow, EnergyToday, EnergyUses, EnergyKpis, EnergyDays, EnergyMeasures, Linky ->
            ctx.live?.roles?.any == true || ctx.server.modules.any { it.role != null }
        EnergySurplus -> AppPage.Solar in ctx.pages || ctx.server.modules.any { it.role != null }
        SolarDays -> ctx.server.withTrait(TraitIds.INVERTER).isNotEmpty() && AppPage.Solar in ctx.pages
        LightScenes, LightRoom -> ctx.server.lights().isNotEmpty() && AppPage.Lights in ctx.pages
        ShutterRoom -> ctx.server.withTrait(TraitIds.COVER).isNotEmpty()
        Favorites -> ctx.server.modules.any { it.favorite }
        PlugSummary, PlugRoom -> ctx.server.modules.any { isPlug(it) }
        PlugButtons -> ctx.server.withTrait(TraitIds.BUTTON).isNotEmpty()
        PlugRemotes -> ctx.server.withTrait(TraitIds.REMOTE_CODES).isNotEmpty()
        PlugVacuums -> ctx.server.withTrait(TraitIds.VACUUM).isNotEmpty()
        PlugFans -> ctx.server.withTrait(TraitIds.FAN).isNotEmpty()
        VentilationValves -> ctx.server.withTrait(TraitIds.VENTILATION_ROOM).isNotEmpty() && AppPage.Ventilation in ctx.pages
        ClimateZones -> ctx.installation?.zones?.isNotEmpty() == true
        ClimateDevices -> ctx.server.withTrait(TraitIds.CLIMATE).isNotEmpty()
        ClimateHeaters -> ctx.server.withTrait(TraitIds.HEATER).isNotEmpty()
        ChargerPage -> ctx.server.withTrait(TraitIds.CHARGER).isNotEmpty() && AppPage.Charging in ctx.pages
        Zones -> ctx.installation?.zones?.isNotEmpty() == true
        Room, Kind, Device -> ctx.devices.isNotEmpty()
        Chart -> ctx.devices.isNotEmpty()
        ZoneHistory -> ctx.installation?.zones?.isNotEmpty() == true
        AirQuality -> ctx.installation?.zones?.any { it.airQuality != null } == true
        Charger, ChargerCurve -> ctx.server.withTrait(TraitIds.CHARGER).isNotEmpty() && AppPage.Charging in ctx.pages
        SolarToday, SolarPanels -> ctx.server.withTrait(TraitIds.INVERTER).isNotEmpty() && AppPage.Solar in ctx.pages
        SolarForecast -> ctx.server.withTrait(TraitIds.FORECAST).isNotEmpty() && AppPage.Solar in ctx.pages
        VentilationHouse -> ctx.server.withTrait(TraitIds.VENTILATION_UNIT).isNotEmpty() && AppPage.Ventilation in ctx.pages
        VentilationRooms -> ctx.server.withTrait(TraitIds.VENTILATION_ROOM).isNotEmpty() && AppPage.Ventilation in ctx.pages
        LightPanel -> ctx.server.withTrait(TraitIds.LIGHT).isNotEmpty() && AppPage.Lights in ctx.pages
        PriceNow, PriceToday -> ctx.installation != null
        else -> true
    }

    companion object {
        /** The kind of a card as saved (a group is a room's or a kind's). */
        fun of(b: DashboardBlock): BlockKind? = when {
            b.type == BlockTypes.GROUP -> if (b.has("type")) Kind else Room
            else -> entries.firstOrNull { it.type == b.type }
        }
    }
}

/** What has to be chosen before a card is added. */
enum class BlockChoice { None, Flow, Room, Kind, Device, Chart, ZoneGroup, Zone, Pages, Light, Measure }

/** The title a card shows while the home is being arranged, so that each can be told apart. */
@Composable
fun blockTitle(b: DashboardBlock, ctx: HomeContext): String {
    val kind = BlockKind.of(b) ?: return stringResource(Res.string.block_unknown)
    return when (kind) {
        BlockKind.Energy -> EnergyFlow.of(b.string("flow"))?.let { stringResource(it.label) } ?: stringResource(kind.label)
        BlockKind.Room -> ctx.rooms.firstOrNull { it.id == b.long("room_id") }?.name ?: stringResource(Res.string.block_no_room)
        BlockKind.Kind -> DeviceKind.byId(b.string("type"))?.let { stringResource(it.label) } ?: stringResource(kind.label)
        BlockKind.Device, BlockKind.Chart -> ctx.devices.firstOrNull { it.id == b.long("device_id") }?.name ?: stringResource(kind.label)
        BlockKind.Zones -> b.string("group") ?: stringResource(kind.label)
        BlockKind.ClimateZones -> b.string("group") ?: stringResource(Res.string.installation_group_default)
        BlockKind.ClimateDevices -> b.string("source")?.let { climateGroupName(it) } ?: stringResource(kind.label)
        BlockKind.LightRoom, BlockKind.ShutterRoom, BlockKind.PlugRoom ->
            listOf(stringResource(kind.label), ctx.rooms.firstOrNull { it.id == b.long("room_id") }?.name ?: stringResource(Res.string.block_no_room)).joinToString(" · ")
        BlockKind.Pages -> b.strings("pages").mapNotNull { id -> AppPage.entries.firstOrNull { it.name == id } }.takeIf { it.isNotEmpty() }
            ?.map { stringResource(it.label) }?.joinToString(" · ") ?: stringResource(kind.label)
        BlockKind.ZoneHistory, BlockKind.AirQuality -> listOfNotNull(stringResource(kind.label), ctx.devices.firstOrNull { it.id == b.long("device_id") }?.name).joinToString(" · ")
        BlockKind.LightPanel -> lightPanelTitle(b, ctx) ?: stringResource(kind.label)
        BlockKind.VentilationRooms -> stringResource(Res.string.block_ventilation_rooms_title, fieldLabel(b.string("field") ?: "humidity"))
        else -> stringResource(kind.label)
    }
}

/** A card of the home; one of a kind this version does not know shows nothing. */
@Composable
fun BlockContent(b: DashboardBlock, ctx: HomeContext, editing: Boolean) {
    when (BlockKind.of(b)) {
        BlockKind.Pages -> PagesBlock(b.strings("pages"), ctx)
        BlockKind.Weather -> if (ctx.weather?.weather != null || editing) WeatherCard(ctx.weather)
        BlockKind.Presence -> PresenceBlock(ctx)
        BlockKind.Energy -> EnergyBlock(EnergyFlow.of(b.string("flow")) ?: EnergyFlow.Solar, ctx)
        BlockKind.EnergyNow -> ctx.live?.takeIf { it.roles.any }?.let { EnergyNowCard(it) } ?: Waiting(b, ctx, editing)
        BlockKind.EnergyToday -> ctx.day?.let { EnergyTodayCard(it) } ?: Waiting(b, ctx, editing)
        BlockKind.EnergyUses -> ctx.live?.takeIf { it.hasUses() }?.let { EnergyUsesCard(it) } ?: Waiting(b, ctx, editing)
        BlockKind.Zones -> ZonesBlock(b.string("group"), ctx)
        BlockKind.Room, BlockKind.Kind -> GroupBlock(b, ctx)
        BlockKind.Device -> b.string("curve")?.let { MeasureBlock(b.long("device_id"), it, ctx) } ?: DeviceBlock(b.long("device_id"), ctx)
        BlockKind.Chart -> ChartBlock(b.long("device_id"), b.strings("fields").ifEmpty { listOfNotNull(b.string("field")) }, b.long("hours")?.toInt() ?: 24, ctx)
        BlockKind.Scenes -> ScenesBlock(b.longs("routine_ids"), ctx)
        BlockKind.ZoneHistory -> zoneBlock(b, ctx)?.let { ZoneHistorySection(ctx.hub, ctx.serverId, it) } ?: Gone()
        BlockKind.AirQuality -> zoneBlock(b, ctx)?.let { z -> z.airQuality?.let { AirQualitySection(ctx.hub, ctx.serverId, z, it) } } ?: Waiting(b, ctx, editing)
        BlockKind.Charger -> charger(b, ctx)?.let { ChargerHero(ctx.serverId, it) } ?: Gone()
        BlockKind.ChargerCurve -> charger(b, ctx)?.let { ChargerPowerCard(ctx.serverId, it) } ?: Gone()
        BlockKind.SolarToday -> {
            val sun = ctx.server.withTrait(TraitIds.FORECAST).firstOrNull()
            SolarNowCard(ctx.live, ctx.day, ctx.server.withTrait(TraitIds.INVERTER), rememberSolarForecast(ctx.hub, ctx.serverId, sun?.id))
        }
        BlockKind.SolarForecast -> ctx.server.withTrait(TraitIds.FORECAST).firstOrNull()?.let { sun ->
            SolarForecastCard(sun, rememberSolarForecast(ctx.hub, ctx.serverId, sun.id), ctx.day)
        } ?: Gone()
        BlockKind.SolarPanels -> ctx.server.withTrait(TraitIds.INVERTER).forEach { InverterCard(it, ctx.server.withTrait(TraitIds.PANEL)) }
        BlockKind.VentilationHouse -> ctx.server.withTrait(TraitIds.VENTILATION_UNIT).firstOrNull()?.let { unit ->
            VentilationHouseCard(ctx.serverId, unit, ctx.server.withTrait(TraitIds.VENTILATION_ROOM).filter { it.sourceId == unit.sourceId })
        } ?: Gone()
        BlockKind.VentilationRooms -> VentilationRoomsBlock(b.string("field") ?: "humidity", b.long("hours")?.toInt() ?: 24, ctx)
        BlockKind.LightPanel -> lightsOf(b, ctx).takeIf { it.isNotEmpty() }?.let { lights ->
            LightPanel(
                ctx.serverId, lights, lightPanelTitle(b, ctx).orEmpty(),
                if (b.has("room_id")) pluralStringResource(Res.plurals.lights_on_of, lights.count { it.stateAs(LightState.serializer())?.on == true }, lights.count { it.stateAs(LightState.serializer())?.on == true }, lights.size)
                else ctx.rooms.firstOrNull { it.id == lights.first().roomId }?.name,
                temperature = b.bool("temperature") != false,
                colors = b.bool("colors") != false,
            )
        } ?: Gone()
        BlockKind.PriceNow -> PriceBlock(ctx, editing)
        BlockKind.PriceToday -> PriceTodayBlock(ctx, editing)
        // An empty cell, to leave room: seen only while arranging.
        BlockKind.Spacer -> if (editing) SectionCard { Muted(stringResource(Res.string.block_spacer)) }
        BlockKind.EnergyKpis -> EnergyKpisBlock(ctx)
        BlockKind.EnergyDays -> ctx.live?.roles?.let { EnergyHistoryCard(ctx.hub, ctx.serverId, it) } ?: Waiting(b, ctx, editing)
        BlockKind.EnergyMeasures -> EnergyMeasuresBlock(ctx)
        BlockKind.EnergySurplus -> EnergySurplusBlock(ctx, editing)
        BlockKind.Linky -> LinkyBlock(ctx, editing)
        BlockKind.SolarDays -> SolarDaysBlock(ctx)
        BlockKind.LightScenes -> LightScenesRow(ctx.serverId, ctx.server)
        BlockKind.LightRoom -> {
            val list = ctx.server.lights().filter { it.roomId == b.long("room_id") }
            if (list.isNotEmpty()) LightRoomCard(ctx.serverId, ctx.rooms.firstOrNull { it.id == b.long("room_id") }, list) { id -> openDevice(ctx, id) }
        }
        BlockKind.ShutterRoom -> {
            val list = ctx.server.withTrait(TraitIds.COVER).filter { it.roomId == b.long("room_id") }
            if (list.isNotEmpty()) ShutterRoomCard(ctx.serverId, ctx.rooms.firstOrNull { it.id == b.long("room_id") }, list) { id -> openDevice(ctx, id) }
        }
        BlockKind.Favorites -> FavoritesCard(ctx)
        BlockKind.PlugSummary -> PlugSummaryCard(ctx)
        BlockKind.PlugRoom -> PlugRoomCard(ctx, b.long("room_id"))
        BlockKind.PlugButtons -> PlugButtonsCard(ctx)
        BlockKind.PlugRemotes -> PlugRemotesCard(ctx)
        BlockKind.PlugVacuums -> PlugVacuumsCard(ctx)
        BlockKind.PlugFans -> PlugFansCard(ctx)
        BlockKind.VentilationValves -> ValvesCard(ctx.server) { id -> openDevice(ctx, id) }
        BlockKind.ClimateZones -> ctx.installation?.let { ClimateGroupCard(ctx.serverId, it, b.string("group"), ctx.nav.openZone) }
        BlockKind.ClimateDevices -> ClimateDevicesBlock(ctx, b.string("source"))
        BlockKind.ClimateHeaters -> HeatersBlock(ctx)
        BlockKind.ChargerPage -> charger(b, ctx)?.let { ChargerPanel(ctx.serverId, it, ctx.nav.openChargeProfiles) } ?: Gone()
        null -> if (editing) Waiting(b, ctx, true)
    }
}

/** Opens the page of a device of the server. */
private fun openDevice(ctx: HomeContext, id: Long) {
    ctx.server.devices.firstOrNull { it.id == id }?.let(ctx.nav.openDevice)
}

/** The lights a light card drives: those of its room, or the one chosen. */
private fun lightsOf(b: DashboardBlock, ctx: HomeContext): List<DeviceView> {
    val lights = ctx.server.withTrait(TraitIds.LIGHT)
    return if (b.has("room_id")) lights.filter { it.roomId == b.long("room_id") } else lights.filter { it.id == b.long("device_id") }
}

/** The name of a light card: its room's, or its light's. */
@Composable
private fun lightPanelTitle(b: DashboardBlock, ctx: HomeContext): String? =
    if (b.has("room_id")) ctx.rooms.firstOrNull { it.id == b.long("room_id") }?.name
    else ctx.server.withTrait(TraitIds.LIGHT).firstOrNull { it.id == b.long("device_id") }?.name

/** The zone a card shows (its device). */
private fun zoneBlock(b: DashboardBlock, ctx: HomeContext): Zone? = ctx.devices.firstOrNull { it.id == b.long("device_id") }?.let { ctx.zoneOf(it) }

/** The charger a card shows: the one chosen, else the first. */
private fun charger(b: DashboardBlock, ctx: HomeContext): DeviceView? {
    val chargers = ctx.server.withTrait(TraitIds.CHARGER)
    return chargers.firstOrNull { it.id == b.long("device_id") } ?: chargers.firstOrNull()
}

@Composable
private fun Gone() = SectionCard { Muted(stringResource(Res.string.block_device_gone)) }

/** A card with nothing to show yet: only while arranging, so that it can be told apart. */
@Composable
private fun Waiting(b: DashboardBlock, ctx: HomeContext, editing: Boolean) {
    if (!editing) return
    SectionCard { Muted(blockTitle(b, ctx)) }
}

/** Tiles of the pages of the installation, with what each does now. */
@Composable
private fun PagesBlock(chosen: List<String>, ctx: HomeContext) {
    val all = shortcutPages(ctx)
    // The pages chosen, in their order; none chosen: all of them.
    val tiles = if (chosen.isEmpty()) all else chosen.mapNotNull { id -> all.firstOrNull { it.name == id } }
    if (tiles.isEmpty()) return
    if (tiles.size == 1) {
        val page = tiles.single()
        val (sub, color, icon) = pageSummary(page, ctx)
        TypeTile(icon, stringResource(page.label), sub, color, onClick = { ctx.nav.openPage(page) }, modifier = Modifier.fillMaxWidth())
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        tiles.chunked(2).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { page ->
                    val (sub, color, icon) = pageSummary(page, ctx)
                    TypeTile(icon, stringResource(page.label), sub, color, onClick = { ctx.nav.openPage(page) }, modifier = Modifier.weight(1f))
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

/** The pages a shortcut can lead to: those of the installation, but the home and the lists. */
fun shortcutPages(ctx: HomeContext) = ctx.pages.filter { it != AppPage.Home && it != AppPage.Settings && it != AppPage.Routines && it != AppPage.Schedules }

/** What a page's tile says now, and how it looks. */
@Composable
private fun pageSummary(page: AppPage, ctx: HomeContext): Triple<String, Color, ImageVector> {
    val d = ctx.server
    return when (page) {
        AppPage.Climate -> {
            val zones = ctx.installation?.zones.orEmpty()
            val on = zones.count { it.on }
            Triple(pluralStringResource(Res.plurals.installation_zones_on, on, on, zones.size), Fz.colors.heat, page.icon)
        }
        AppPage.Lights -> {
            val lights = d.lights()
            val on = lights.count { it.available && it.stateAs(LightState.serializer())?.on == true }
            Triple(pluralStringResource(Res.plurals.lights_on_of, on, on, lights.size), Fz.colors.light, page.icon)
        }
        AppPage.Shutters -> {
            val covers = d.withTrait(TraitIds.COVER)
            val open = covers.count { it.available && (it.stateAs(CoverPositionState.serializer())?.position ?: 0) > 0 }
            Triple(pluralStringResource(Res.plurals.shutters_open_of, open, open, covers.size), Fz.colors.shutter, page.icon)
        }
        AppPage.Plugs -> {
            val plugs = d.modules.filter { isPlug(it) }
            val on = plugs.count { isOn(it) }
            Triple(pluralStringResource(Res.plurals.plugs_on_of, on, on, plugs.size), Fz.colors.warning, page.icon)
        }
        AppPage.Ventilation -> {
            val level = ventilationLevel(d.withTrait(TraitIds.VENTILATION_ROOM).mapNotNull { it.stateAs(VentilationRoomState.serializer()) })
            Triple(level?.let { stringResource(Res.string.ventilation_level_short, it) } ?: "–", Fz.colors.air, page.icon)
        }
        AppPage.Energy -> {
            val solar = d.modules.filter { it.role == "solar" }.sumOf { it.stateAs(EnergyPowerState.serializer())?.power ?: 0.0 }
            val grid = d.modules.filter { it.role == "grid" }.sumOf { it.stateAs(EnergyPowerState.serializer())?.power ?: 0.0 }
            val sub = when {
                solar > 0 -> stringResource(Res.string.energy_tile_solar, formatPower(solar))
                d.modules.any { it.role == "grid" } -> stringResource(Res.string.energy_tile_grid, formatPower(grid))
                else -> stringResource(Res.string.energy_tile)
            }
            Triple(sub, Fz.colors.warning, page.icon)
        }
        AppPage.Solar -> {
            val power = d.withTrait(TraitIds.INVERTER).sumOf { it.stateAs(EnergyPowerState.serializer())?.power ?: 0.0 }
            Triple(formatPower(power), Fz.colors.warning, page.icon)
        }
        AppPage.Charging -> {
            val c = d.withTrait(TraitIds.CHARGER).firstOrNull()
            val shown = c?.stateAs(EvChargerState.serializer())?.shown ?: ChargerShown.Available
            val power = c?.stateAs(EnergyPowerState.serializer())?.power ?: 0.0
            val sub = if (shown == ChargerShown.Charging) formatPower(power) else chargerLabel(shown)
            // At a glance: a car plugged in, charging, or nothing.
            when (shown) {
                ChargerShown.Charging -> Triple(sub, MaterialTheme.colorScheme.primary, FzIcons.PlugZap)
                ChargerShown.Paused, ChargerShown.Plugged -> Triple(sub, MaterialTheme.colorScheme.primary, FzIcons.Car)
                ChargerShown.Fault -> Triple(sub, MaterialTheme.colorScheme.error, FzIcons.PlugZap)
                ChargerShown.Available -> Triple(sub, Fz.colors.muted, FzIcons.Plug)
            }
        }
        else -> Triple("", page.color(), page.icon)
    }
}

/** One flow of the home now, with its curve of the day. */
@Composable
private fun EnergyBlock(flow: EnergyFlow, ctx: HomeContext) {
    val live = ctx.live
    val value = when (flow) {
        EnergyFlow.Solar -> live?.solar
        EnergyFlow.Home -> live?.home
        EnergyFlow.Battery -> live?.battery
        EnergyFlow.Grid -> live?.grid
    }
    val sub = when (flow) {
        EnergyFlow.Solar -> ctx.day?.totals?.production?.let { stringResource(Res.string.energy_today_value, formatEnergy(it)) }
        EnergyFlow.Home -> live?.let { l ->
            val s = l.solar ?: 0.0
            val h = l.home ?: 0.0
            if (s > 0 && h > 0) stringResource(Res.string.energy_solar_share, (minOf(s, h) / h * 100).roundToInt()) else null
        }
        EnergyFlow.Battery -> value?.let { stringResource(if (it >= 0) Res.string.energy_battery_charging else Res.string.energy_battery_discharging) }
        EnergyFlow.Grid -> value?.let { stringResource(if (it >= 0) Res.string.energy_grid_buys else Res.string.energy_grid_sells) }
    }
    val color = when (flow) {
        EnergyFlow.Solar -> Fz.colors.warning
        EnergyFlow.Battery -> Fz.colors.success
        EnergyFlow.Grid -> Fz.colors.cool
        EnergyFlow.Home -> MaterialTheme.colorScheme.primary
    }
    val points = ctx.day?.points.orEmpty().mapNotNull { p ->
        when (flow) {
            EnergyFlow.Solar -> p.solar
            EnergyFlow.Home -> p.home
            EnergyFlow.Battery -> p.battery
            EnergyFlow.Grid -> p.grid
        }?.let { listOf(p.ts.toDouble(), it) }
    }
    SectionCard(Modifier.clickable { ctx.nav.openPage(AppPage.Energy) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(flow.icon, null, Modifier.size(14.dp), tint = color)
            Spacer(Modifier.width(6.dp))
            Text(stringResource(flow.label), fontSize = 12.sp, color = color, maxLines = 1)
        }
        Text(formatPower(value), fontSize = 22.sp, fontWeight = FontWeight.SemiBold)
        if (sub != null) Caption(sub, maxLines = 1)
        if (points.size > 1) Sparkline(points, color, Modifier.fillMaxWidth().height(36.dp))
    }
}

/** The zones of a group of the installation (all without one), as on the climate page. */
@Composable
private fun ZonesBlock(group: String?, ctx: HomeContext) {
    val zones = ctx.installation?.zones.orEmpty().filter { group == null || it.group == group }
    if (zones.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        zones.chunked(2).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                row.forEach { zone ->
                    ZoneCard(
                        zone = zone,
                        status = ctx.commandStatus[commandKey(ctx.serverId, zone)],
                        onToggle = { ctx.hub.control(ctx.serverId, zone, ZoneCommand(on = it)) },
                        onSetpoint = { ctx.hub.control(ctx.serverId, zone, ZoneCommand(setpoint = it)) },
                        onClick = { ctx.nav.openZone(zone) },
                        modifier = Modifier.weight(1f),
                    )
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

/** The devices of a room, or of a kind, each driven from its line. */
@Composable
private fun GroupBlock(b: DashboardBlock, ctx: HomeContext) {
    val kind = DeviceKind.byId(b.string("type"))
    val hidden = b.longs("hidden").toSet()
    val list = ctx.devices
        .filter { if (b.has("type")) it.deviceKind == kind else it.roomId == b.long("room_id") }
        .filter { it.shownOnCards() && it.id !in hidden }
    val temps = list.mapNotNull { d -> ctx.zoneOf(d)?.roomTemp }
    val meta = when {
        temps.size > 1 -> stringResource(Res.string.block_average, formatTemp(temps.average()))
        temps.size == 1 -> formatTemp(temps.first())
        else -> pluralStringResource(Res.plurals.block_devices, list.size, list.size)
    }
    val page = kind?.page?.takeIf { it in ctx.pages }
    DeviceGroupCard(blockTitle(b, ctx), meta, trailing = {
        if (page != null) {
            Spacer(Modifier.width(4.dp))
            Icon(FzIcons.ChevronRight, null, Modifier.size(18.dp).clickable { ctx.nav.openPage(page) }, tint = Fz.colors.muted)
        }
    }) {
        if (list.isEmpty()) Muted(stringResource(Res.string.block_empty))
        list.forEach { d -> DeviceEntry(d, ctx) }
    }
}

/** A device alone: a zone as on the climate page, anything else on its line. */
@Composable
private fun DeviceBlock(id: Long?, ctx: HomeContext) {
    val d = ctx.devices.firstOrNull { it.id == id }
    if (d == null) {
        SectionCard { Muted(stringResource(Res.string.block_device_gone)) }
        return
    }
    val zone = ctx.zoneOf(d)
    if (zone != null) {
        ZoneCard(
            zone = zone,
            status = ctx.commandStatus[commandKey(ctx.serverId, zone)],
            onToggle = { ctx.hub.control(ctx.serverId, zone, ZoneCommand(on = it)) },
            onSetpoint = { ctx.hub.control(ctx.serverId, zone, ZoneCommand(setpoint = it)) },
            onClick = { ctx.nav.openZone(zone) },
            modifier = Modifier.fillMaxWidth(),
        )
        return
    }
    DeviceGroupCard(d.name, stringResource(d.deviceKind.label)) { DeviceEntry(d, ctx) }
}

/** The curves of a device over the last hours: its measures now, and how they went. */
@Composable
private fun ChartBlock(id: Long?, fields: List<String>, hours: Int, ctx: HomeContext) {
    val d = ctx.devices.firstOrNull { it.id == id }
    var history by remember(id, hours) { mutableStateOf<DeviceHistory?>(null) }
    LaunchedEffect(ctx.serverId, id, hours) {
        if (id == null) return@LaunchedEffect
        while (true) {
            runCatching { ctx.hub.api(ctx.serverId)?.deviceHistory(id, hours, 96) }.getOrNull()?.let { history = it }
            // History points are written every 5 minutes.
            delay(300_000)
        }
    }
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(d?.name ?: stringResource(Res.string.block_device_gone), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Caption(com.breezone.app.ui.components.periodLabel(hours))
        }
        val colors = listOf(MaterialTheme.colorScheme.primary, Fz.colors.warning, Fz.colors.cool, Fz.colors.success)
        fields.forEachIndexed { i, field ->
            val points = history?.series?.get(field).orEmpty()
            val color = colors[i % colors.size]
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(fieldLabel(field), fontSize = 12.sp, color = color, modifier = Modifier.weight(1f))
                points.lastOrNull()?.getOrNull(1)?.let { Text(fieldValue(field, it), fontWeight = FontWeight.SemiBold) }
            }
            if (points.size > 1) Sparkline(points, color, Modifier.fillMaxWidth().height(64.dp))
        }
        if (history != null && fields.all { history?.series?.get(it).isNullOrEmpty() }) Muted(stringResource(Res.string.block_chart_empty))
    }
}

/** A measure alone: its value large and its curve of the last 24 hours, as the figures of a page. */
@Composable
private fun MeasureBlock(id: Long?, field: String, ctx: HomeContext) {
    val d = ctx.devices.firstOrNull { it.id == id }
    var history by remember(id) { mutableStateOf<DeviceHistory?>(null) }
    LaunchedEffect(ctx.serverId, id) {
        if (id == null) return@LaunchedEffect
        while (true) {
            runCatching { ctx.hub.api(ctx.serverId)?.deviceHistory(id, 24, 96) }.getOrNull()?.let { history = it }
            delay(300_000)
        }
    }
    if (d == null) return Gone()
    val points = history?.series?.get(field).orEmpty()
    val now = (d.state?.get(field) as? kotlinx.serialization.json.JsonPrimitive)?.content?.toDoubleOrNull() ?: points.lastOrNull()?.getOrNull(1)
    val color = if (d.role == "solar") Fz.colors.warning else MaterialTheme.colorScheme.primary
    SectionCard(Modifier.clickable { ctx.nav.openDevice(d) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(d.deviceKind.icon, null, Modifier.size(14.dp), tint = color)
            Spacer(Modifier.width(6.dp))
            Text(d.name, fontSize = 12.sp, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Text(now?.let { fieldValue(field, it) } ?: "–", fontSize = 22.sp, fontWeight = FontWeight.SemiBold)
        if (points.size > 1) Sparkline(points, color, Modifier.fillMaxWidth().height(48.dp))
        else if (history != null) Caption(stringResource(Res.string.block_curve_later))
    }
}

/** One measure of every ventilated room, one curve each, with what each says now. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun VentilationRoomsBlock(field: String, hours: Int, ctx: HomeContext) {
    val rooms = ctx.server.withTrait(TraitIds.VENTILATION_ROOM).sortedBy { it.name }
    var histories by remember(field, hours) { mutableStateOf<Map<Long, DeviceHistory>>(emptyMap()) }
    LaunchedEffect(ctx.serverId, rooms.map { it.id }, hours) {
        while (true) {
            val api = ctx.hub.api(ctx.serverId) ?: break
            histories = rooms.mapNotNull { r -> runCatching { api.deviceHistory(r.id, hours, if (hours > 24) 168 else 96) }.getOrNull()?.let { r.id to it } }.toMap()
            delay(300_000)
        }
    }
    val palette = listOf(MaterialTheme.colorScheme.primary, Fz.colors.warning, Fz.colors.cool, Fz.colors.success, Fz.colors.heat, Fz.colors.air, Fz.colors.light)
    val curves = rooms.mapIndexed { i, r -> Triple(r, palette[i % palette.size], histories[r.id]?.series?.get(field).orEmpty()) }.filter { it.third.isNotEmpty() }
    val from = remember(hours, histories) { kotlin.time.Clock.System.now().epochSeconds - hours * 3600L }
    SectionCard(Modifier.clickable { ctx.nav.openPage(AppPage.Ventilation) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(Res.string.block_ventilation_rooms_title, fieldLabel(field)), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Caption(com.breezone.app.ui.components.periodLabel(hours))
        }
        val hoursAgo = stringResource(Res.string.chart_hours_ago, "{n}")
        val daysAgo = stringResource(Res.string.chart_days_ago, "{n}")
        if (curves.isEmpty()) {
            Muted(stringResource(if (histories.isEmpty()) Res.string.block_loading else Res.string.block_chart_empty))
        } else {
            LinesChart(
                curves.map { TimeSeries(it.third, it.second) },
                from, hours,
                label = { x ->
                    val ago = if (hours > 24) ((hours - x) / 24).roundToInt() else (hours - x).roundToInt()
                    when {
                        ago == 0 -> "0"
                        hours > 24 -> daysAgo.replace("{n}", ago.toString())
                        else -> hoursAgo.replace("{n}", ago.toString())
                    }
                },
                modifier = Modifier.fillMaxWidth().height(160.dp),
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                curves.forEach { (r, color, points) ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Box(Modifier.size(8.dp).background(color, CircleShape))
                        Spacer(Modifier.width(4.dp))
                        Text(r.name, fontSize = 12.sp)
                        points.lastOrNull()?.getOrNull(1)?.let {
                            Spacer(Modifier.width(4.dp))
                            Text(fieldValue(field, it), fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        }
                    }
                }
            }
        }
    }
}

/** The price of the kWh now, with the Tempo colours of today and tomorrow. */
@Composable
private fun PriceBlock(ctx: HomeContext, editing: Boolean) {
    val price = rememberPrice(ctx, today = false)
    val now = price?.now
    if (now == null) {
        if (editing) SectionCard { Muted(stringResource(Res.string.price_none)) }
        return
    }
    SectionCard(Modifier.clickable { ctx.nav.openPage(AppPage.Energy) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(FzIcons.Euro, null, Modifier.size(14.dp), tint = MaterialTheme.colorScheme.primary)
            Spacer(Modifier.width(6.dp))
            Text(stringResource(Res.string.price_now), fontSize = 12.sp, color = MaterialTheme.colorScheme.primary, maxLines = 1)
        }
        Text(formatPrice(now.price, price.currency.orEmpty()), fontSize = 22.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
        listOf(now.slot, now.profileName).filter { it.isNotBlank() }.takeIf { it.isNotEmpty() }?.let { Caption(it.joinToString(" · "), maxLines = 1) }
        price.tempo?.let { t ->
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                TempoDay(stringResource(Res.string.tempo_today), t.today, Modifier.weight(1f))
                TempoDay(stringResource(Res.string.tempo_tomorrow), t.tomorrow, Modifier.weight(1f))
            }
        }
    }
}

/** The price of the installation, read again every minute. */
@Composable
private fun rememberPrice(ctx: HomeContext, today: Boolean): PriceView? {
    val id = ctx.installation?.id
    var price by remember(id) { mutableStateOf<PriceView?>(null) }
    LaunchedEffect(ctx.serverId, id) {
        if (id == null) return@LaunchedEffect
        while (true) {
            runCatching { ctx.hub.api(ctx.serverId)?.let { if (today) it.priceToday(id) else it.price(id) } }.getOrNull()?.let { price = it }
            delay(60_000)
        }
    }
    return price
}

/** The price of the kWh today: now, the next change, the slots of the day on a band, and Tempo. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PriceTodayBlock(ctx: HomeContext, editing: Boolean) {
    val price = rememberPrice(ctx, today = true)
    val now = price?.now
    if (price == null || now == null) {
        if (editing) SectionCard { Muted(stringResource(Res.string.price_none)) }
        return
    }
    val currency = price.currency
    val periods = price.periods
    val at = nowSeconds()
    val low = periods.minOfOrNull { it.price } ?: now.price
    val high = periods.maxOfOrNull { it.price } ?: now.price
    val cheap = Fz.colors.success
    val dear = Fz.colors.warning
    val tone = { p: Double -> lerp(cheap, dear, if (high > low) ((p - low) / (high - low)).toFloat() else 0f) }
    SectionCard(Modifier.clickable { ctx.nav.openPage(AppPage.Energy) }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(FzIcons.Euro, null, Modifier.size(14.dp), tint = MaterialTheme.colorScheme.primary)
            Spacer(Modifier.width(6.dp))
            Text(stringResource(Res.string.price_today_title), fontSize = 12.sp, color = MaterialTheme.colorScheme.primary, maxLines = 1)
        }
        Text(stringResource(Res.string.price_per_kwh, formatPrice(now.price, currency)), fontSize = 22.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
        val next = periods.firstOrNull { it.start > at && it.price != now.price }
        val nextText = next?.let { stringResource(Res.string.price_next, it.slot.ifBlank { stringResource(Res.string.price_change) }, clock(it.start), formatPrice(it.price, currency)) }
        listOfNotNull(now.slot.takeIf { it.isNotBlank() }, now.profileName.takeIf { it.isNotBlank() }, nextText).takeIf { it.isNotEmpty() }?.let { Caption(it.joinToString(" · ")) }
        if (periods.isNotEmpty()) {
            val first = periods.first().start
            val last = periods.last().end
            val span = (last - first).coerceAtLeast(1)
            Spacer(Modifier.height(8.dp))
            Box(Modifier.fillMaxWidth().height(22.dp).clip(RoundedCornerShape(6.dp))) {
                Row(Modifier.matchParentSize(), horizontalArrangement = Arrangement.spacedBy(1.dp)) {
                    periods.forEach { p ->
                        Box(Modifier.weight((p.end - p.start).coerceAtLeast(1).toFloat()).fillMaxHeight().background(tone(p.price).copy(alpha = if (p.end <= at) 0.25f else 0.6f)))
                    }
                }
                if (at in first..last) {
                    Box(Modifier.fillMaxWidth(((at - first).toFloat() / span).coerceIn(0.005f, 1f)).fillMaxHeight()) {
                        Box(Modifier.align(Alignment.CenterEnd).width(2.dp).fillMaxHeight().background(MaterialTheme.colorScheme.onSurface))
                    }
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Caption(clock(first))
                Caption(clock(first + span / 2))
                Caption(clock(last))
            }
            val slots = periods.distinctBy { it.slot to it.price }.sortedBy { it.price }
            if (slots.size > 1) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    slots.forEach { s ->
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(8.dp).background(tone(s.price), CircleShape))
                            Spacer(Modifier.width(5.dp))
                            Text(listOf(s.slot, formatPrice(s.price, currency)).filter { it.isNotBlank() }.joinToString(" · "), fontSize = 12.sp, maxLines = 1)
                        }
                    }
                }
            }
        }
        price.tempo?.let { t ->
            Spacer(Modifier.height(4.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                TempoDay(stringResource(Res.string.tempo_today), t.today, Modifier.weight(1f))
                TempoDay(stringResource(Res.string.tempo_tomorrow), t.tomorrow, Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun TempoDay(label: String, color: DayColor?, modifier: Modifier) {
    Column(modifier) {
        Caption(label, maxLines = 1)
        Row(verticalAlignment = Alignment.CenterVertically) {
            val tone = when (color) {
                DayColor.Blue -> Fz.colors.cool
                DayColor.White -> MaterialTheme.colorScheme.onSurface
                DayColor.Red -> MaterialTheme.colorScheme.error
                null -> Fz.colors.muted
            }
            Box(Modifier.size(9.dp).background(tone, CircleShape))
            Spacer(Modifier.width(5.dp))
            Text(
                stringResource(
                    when (color) {
                        DayColor.Blue -> Res.string.tempo_blue
                        DayColor.White -> Res.string.tempo_white
                        DayColor.Red -> Res.string.tempo_red
                        null -> Res.string.tempo_unknown
                    },
                ),
                fontSize = 13.sp, fontWeight = if (color != null) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

/** A price of the kWh: four decimals, as on a bill. */
fun formatPrice(v: Double, currency: String): String {
    val tenThousandths = kotlin.math.round(v * 10_000).toLong()
    val text = "${tenThousandths / 10_000},${(tenThousandths % 10_000).toString().padStart(4, '0')}"
    return if (currency == "EUR" || currency.isEmpty()) "$text €" else "$text $currency"
}

/** The name of a measure kept in history, when the app knows it. */
fun fieldResource(field: String): StringResource? = when (field) {
    "power" -> Res.string.field_power
    "energy", "energy_total", "session_energy" -> Res.string.field_energy
    "energy_in" -> Res.string.field_energy_in
    "energy_out" -> Res.string.field_energy_out
    "room_temp", "temperature" -> Res.string.field_temperature
    "setpoint" -> Res.string.field_setpoint
    "humidity" -> Res.string.field_humidity
    "co2" -> Res.string.field_co2
    "flow" -> Res.string.field_flow
    "level", "brightness", "position" -> Res.string.field_level
    "voltage" -> Res.string.field_voltage
    "current" -> Res.string.field_current
    else -> null
}

/** The name of a measure kept in history. */
@Composable
fun fieldLabel(field: String): String = fieldResource(field)?.let { stringResource(it) } ?: field.replace('_', ' ')

/** A value of a measure, with its unit. */
fun fieldValue(field: String, v: Double): String = when (field) {
    "power" -> formatPower(v)
    "energy", "energy_total", "session_energy", "energy_in", "energy_out" -> formatEnergy(v)
    "voltage" -> "${v.roundToInt()} V"
    "current" -> ((v * 10).roundToInt() / 10.0).toString().replace('.', decimalSeparator()) + " A"
    "room_temp", "temperature", "setpoint" -> formatTemp(v)
    "humidity", "level", "brightness", "position" -> "${v.roundToInt()} %"
    "co2" -> "${v.roundToInt()} ppm"
    "flow" -> "${v.roundToInt()} m³/h"
    else -> ((v * 10).roundToInt() / 10.0).toString().replace('.', decimalSeparator())
}

/** Scenes launched in one tap: those chosen, else those of this installation. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ScenesBlock(ids: List<Long>, ctx: HomeContext) {
    val scope = rememberCoroutineScope()
    val list = ctx.routines.orEmpty().filter { r ->
        if (ids.isNotEmpty()) r.id in ids else r.actions.any { it.deviceId != null || it.installationId == ctx.installation?.id }
    }
    SectionCard {
        Text(stringResource(Res.string.block_scenes), style = MaterialTheme.typography.titleMedium)
        when {
            ctx.routines == null -> Unit
            list.isEmpty() -> Muted(stringResource(Res.string.block_scenes_empty))
            else -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                list.forEach { r ->
                    FilledTonalButton(
                        enabled = ctx.installation?.rights?.routines != false,
                        onClick = {
                            ctx.hub.launchAttempt(scope) {
                                val result = ctx.hub.api(ctx.serverId)?.runRoutine(r.id) ?: return@launchAttempt
                                val failed = result.results.count { !it.ok }
                                ctx.hub.notify(
                                    if (failed > 0) getPluralString(Res.plurals.routines_ran_with_failures, failed, r.name, failed)
                                    else getString(Res.string.routines_ran, r.name),
                                )
                            }
                        },
                    ) {
                        Icon(FzIcons.Play, null, Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text(r.name, maxLines = 1)
                    }
                }
            }
        }
    }
}

/** Whether this user is at home: the automations that depend on it follow. */
@Composable
private fun PresenceBlock(ctx: HomeContext) {
    val scope = rememberCoroutineScope()
    var presence by remember(ctx.serverId) { mutableStateOf<Presence?>(null) }
    LaunchedEffect(ctx.serverId) {
        while (true) {
            runCatching { ctx.hub.api(ctx.serverId)?.presence() }.getOrNull()?.let { presence = it }
            delay(60_000)
        }
    }
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(FzIcons.House, null, Modifier.size(18.dp), tint = if (presence?.me == true) MaterialTheme.colorScheme.primary else Fz.colors.muted)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(stringResource(Res.string.automations_home))
                presence?.someoneHome?.let { Caption(stringResource(if (it) Res.string.presence_someone else Res.string.presence_nobody)) }
            }
            Switch(
                checked = presence?.me == true,
                enabled = presence != null,
                onCheckedChange = { home -> ctx.hub.launchAttempt(scope) { ctx.hub.api(ctx.serverId)?.setPresence(home)?.let { presence = it } } },
            )
        }
    }
}

/** The groups of zones of the installation, to choose the one a zones card shows. */
fun zoneGroups(inst: Installation?): List<String?> = groupZones(inst?.zones.orEmpty()).map { it.first }
