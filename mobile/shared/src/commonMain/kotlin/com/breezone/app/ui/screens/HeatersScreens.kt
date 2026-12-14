package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.ClimateHeaterMode
import com.breezone.app.data.ClimateHeaterState
import com.breezone.app.data.DeviceHistory
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnvironmentSensorState
import com.breezone.app.data.Hub
import com.breezone.app.data.Periods
import com.breezone.app.data.Room
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.TraitIds
import com.breezone.app.resources.*
import com.breezone.app.ui.components.PeriodChips
import com.breezone.app.ui.components.Sparkline
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.home.HomeContext
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import com.breezone.app.ui.theme.TempStyle
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject
import kotlin.math.roundToInt

/** The modes of the cards and of « Tous »; Confort -1 and -2 are on the screen of the room. */
private val MAIN_MODES = listOf(ClimateHeaterMode.Schedule, ClimateHeaterMode.Comfort, ClimateHeaterMode.Eco, ClimateHeaterMode.Frost, ClimateHeaterMode.Off)

private val ClimateHeaterMode.wire get() = when (this) {
    ClimateHeaterMode.Schedule -> "schedule"
    ClimateHeaterMode.Comfort -> "comfort"
    ClimateHeaterMode.Comfort1 -> "comfort_1"
    ClimateHeaterMode.Comfort2 -> "comfort_2"
    ClimateHeaterMode.Eco -> "eco"
    ClimateHeaterMode.Frost -> "frost"
    ClimateHeaterMode.Off -> "off"
}

private val ClimateHeaterMode.text: StringResource get() = when (this) {
    ClimateHeaterMode.Schedule -> Res.string.heater_mode_schedule
    ClimateHeaterMode.Comfort -> Res.string.heater_mode_comfort
    ClimateHeaterMode.Comfort1 -> Res.string.heater_mode_comfort_1
    ClimateHeaterMode.Comfort2 -> Res.string.heater_mode_comfort_2
    ClimateHeaterMode.Eco -> Res.string.heater_mode_eco
    ClimateHeaterMode.Frost -> Res.string.heater_mode_frost
    ClimateHeaterMode.Off -> Res.string.heater_mode_off
}

private val ClimateHeaterMode.icon: ImageVector get() = when (this) {
    ClimateHeaterMode.Schedule -> FzIcons.CalendarClock
    ClimateHeaterMode.Comfort, ClimateHeaterMode.Comfort1, ClimateHeaterMode.Comfort2 -> FzIcons.Flame
    ClimateHeaterMode.Eco -> FzIcons.Moon
    ClimateHeaterMode.Frost -> FzIcons.Snowflake
    ClimateHeaterMode.Off -> FzIcons.Power
}

/** The tones of the zones: heat for Confort, the purple of the fan for Éco, cool for Hors-gel. */
@Composable
private fun ClimateHeaterMode.color(): Color = when (this) {
    ClimateHeaterMode.Schedule -> MaterialTheme.colorScheme.primary
    ClimateHeaterMode.Comfort, ClimateHeaterMode.Comfort1, ClimateHeaterMode.Comfort2 -> Fz.colors.heat
    ClimateHeaterMode.Eco -> Fz.colors.fan
    ClimateHeaterMode.Frost -> Fz.colors.cool
    ClimateHeaterMode.Off -> Fz.colors.muted
}

private fun DeviceView.heater() = stateAs(ClimateHeaterState.serializer()) ?: ClimateHeaterState()

/** The modes a heater takes: those it lists, every mode when it lists none. */
private fun DeviceView.heaterModes(): List<ClimateHeaterMode> {
    val listed = heater().modes.orEmpty()
    return ClimateHeaterMode.entries.filter { listed.isEmpty() || it.wire in listed }
}

/** The heaters of a room, or a heater put in no room (on its own). */
data class HeaterRoom(val key: String, val name: String, val room: Room?, val heaters: List<DeviceView>)

/** The page of the room of a heater: `r<room id>`, or `d<device id>` for a heater in no room. */
fun heaterRoomKey(d: DeviceView): String = d.roomId?.let { "r$it" } ?: "d${d.id}"

/** The heaters by room, in the order of the rooms; those in no room come last, one each. */
fun heaterRooms(server: ServerDevices, devices: List<DeviceView> = server.withTrait(TraitIds.HEATER)): List<HeaterRoom> {
    val heaters = devices.filter { it.has(TraitIds.HEATER) }
    val rooms = server.rooms.sortedBy { it.position }
    val byRoom = rooms.mapNotNull { r -> heaters.filter { it.roomId == r.id }.takeIf { it.isNotEmpty() }?.let { HeaterRoom("r${r.id}", r.name, r, it) } }
    val alone = heaters.filter { d -> rooms.none { it.id == d.roomId } }.map { HeaterRoom("d${it.id}", it.name, null, listOf(it)) }
    return byRoom + alone
}

private fun commonModes(heaters: List<DeviceView>) = ClimateHeaterMode.entries.filter { m -> heaters.all { m in it.heaterModes() } }

private fun sharedMode(heaters: List<DeviceView>): ClimateHeaterMode? = heaters.map { it.heater().mode }.distinct().singleOrNull()

private data class RoomReadings(val temp: Double?, val humidity: Double?, val power: Double?, val reader: DeviceView?, val field: String)

/** What the room reads: the temperature of its heaters, else of a sensor; the humidity of a sensor. */
private fun readings(room: HeaterRoom, server: ServerDevices): RoomReadings {
    val sensors = room.room?.let { r -> server.modules.filter { it.roomId == r.id && it.traits.any { t -> t.startsWith("environment.sensor@") } } }.orEmpty()
    val env = sensors.mapNotNull { it.stateAs(EnvironmentSensorState.serializer()) }
    val heaterTemps = room.heaters.mapNotNull { it.heater().roomTemp }
    val temp = heaterTemps.average().takeIf { heaterTemps.isNotEmpty() } ?: env.mapNotNull { it.temperature }.takeIf { it.isNotEmpty() }?.average()
    val humidity = env.mapNotNull { it.humidity }.takeIf { it.isNotEmpty() }?.average()
    val power = room.heaters.mapNotNull { it.heater().power }.takeIf { it.isNotEmpty() }?.sum()
    val heater = room.heaters.firstOrNull { it.heater().roomTemp != null }
    val sensor = sensors.firstOrNull { it.stateAs(EnvironmentSensorState.serializer())?.temperature != null }
    return RoomReadings(temp, humidity, power, heater ?: sensor, if (heater != null) "room_temp" else "temperature")
}

/** Sets a mode on heaters: those that do not take it keep theirs. */
private fun setMode(hub: Hub, serverId: String, heaters: List<DeviceView>, mode: ClimateHeaterMode) {
    heaters.filter { it.usable && mode in it.heaterModes() }.forEach { d ->
        val params = buildJsonObject { put("mode", mode.wire) }
        hub.act(serverId, d, "climate.heater", "set", params, params)
    }
}

/** The modes as chips with their icon, scrolled sideways, as the modes of an Airzone system. */
@Composable
private fun HeaterModeChips(current: ClimateHeaterMode?, modes: List<ClimateHeaterMode>, allowed: List<ClimateHeaterMode>, enabled: Boolean, onMode: (ClimateHeaterMode) -> Unit) {
    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        modes.forEach { mode -> HeaterModeChip(mode, current == mode, enabled && mode in allowed, onMode) }
    }
}

@Composable
private fun HeaterModeChip(mode: ClimateHeaterMode, selected: Boolean, enabled: Boolean, onMode: (ClimateHeaterMode) -> Unit) {
    val color = mode.color()
    FilterChip(
        selected = selected,
        enabled = enabled,
        onClick = { if (!selected) onMode(mode) },
        label = { Text(stringResource(mode.text)) },
        leadingIcon = { Icon(mode.icon, null, Modifier.size(16.dp), tint = if (selected) color else Fz.colors.muted) },
        shape = Fz.shapes.button,
        colors = FilterChipDefaults.filterChipColors(selectedContainerColor = color.copy(alpha = 0.16f), selectedLabelColor = color),
    )
}

/** The state of the heaters of a room: their mode in its color, « Modes différents » otherwise. */
@Composable
private fun HeaterStatus(heaters: List<DeviceView>) {
    val mode = sharedMode(heaters)
    when {
        heaters.none { it.available } -> Text(stringResource(Res.string.climate_device_unavailable), color = Fz.colors.muted, fontSize = 13.sp)
        mode == null -> Text(stringResource(Res.string.heaters_mixed), color = Fz.colors.muted, fontSize = 13.sp)
        mode == ClimateHeaterMode.Off -> Text(stringResource(mode.text), color = Fz.colors.muted, fontSize = 13.sp)
        else -> Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(mode.icon, null, tint = mode.color(), modifier = Modifier.size(13.dp))
            Spacer(Modifier.width(4.dp))
            Text(stringResource(mode.text), color = mode.color(), fontSize = 13.sp, fontWeight = FontWeight.Medium)
        }
    }
}

private val CardShape = RoundedCornerShape(26.dp)

/** A room heated by electric heaters: the look of a zone, its modes under the temperature. */
@Composable
private fun HeaterRoomCard(ctx: HomeContext, room: HeaterRoom) {
    val r = readings(room, ctx.server)
    val mode = sharedMode(room.heaters)
    val tone = mode?.takeIf { it != ClimateHeaterMode.Off }?.color()
    var trend by remember(r.reader?.id) { mutableStateOf<List<List<Double>>?>(null) }
    LaunchedEffect(ctx.serverId, r.reader?.id) {
        val reader = r.reader ?: return@LaunchedEffect
        trend = runCatching { ctx.hub.api(ctx.serverId)?.deviceHistory(reader.id) }.getOrNull()?.series?.get(r.field)
    }
    val card = Fz.colors.card
    Column(
        Modifier
            .fillMaxWidth()
            .clip(CardShape)
            .background(if (tone != null) Brush.linearGradient(listOf(tone.copy(alpha = 0.16f), card)) else Brush.linearGradient(listOf(card, card)))
            .border(1.dp, tone?.copy(alpha = 0.55f) ?: MaterialTheme.colorScheme.outlineVariant, CardShape)
            .clickable { ctx.nav.openDevice(room.heaters.first()) }
            .padding(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(room.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
            Icon(FzIcons.ChevronRight, null, Modifier.size(16.dp), tint = Fz.colors.muted)
        }
        HeaterStatus(room.heaters)
        trend?.takeIf { it.size > 1 }?.let {
            Spacer(Modifier.height(8.dp))
            Sparkline(it, tone ?: Fz.colors.muted.copy(alpha = 0.7f), Modifier.fillMaxWidth().height(28.dp))
        }
        Spacer(Modifier.height(8.dp))
        Text(formatTemp(r.temp), style = TempStyle, fontSize = 40.sp, letterSpacing = (-1).sp)
        r.humidity?.let {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(FzIcons.Droplet, null, Modifier.size(13.dp), tint = Fz.colors.muted)
                Spacer(Modifier.width(4.dp))
                Caption(stringResource(Res.string.common_percent, it.roundToInt()))
            }
        }
        Spacer(Modifier.height(8.dp))
        HeaterModeChips(mode, MAIN_MODES, commonModes(room.heaters), room.heaters.any { it.usable }) { setMode(ctx.hub, ctx.serverId, room.heaters, it) }
    }
}

/** The electric heaters of the page by room, with one control for all of them. */
@Composable
internal fun HeatersBlock(ctx: HomeContext) {
    val rooms = heaterRooms(ctx.server)
    if (rooms.isEmpty()) return
    val heaters = rooms.flatMap { it.heaters }
    val power = heaters.mapNotNull { it.heater().power }.takeIf { it.isNotEmpty() }?.sum()
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Column(Modifier.fillMaxWidth().padding(top = 8.dp)) {
            Text(stringResource(Res.string.heaters_title), style = MaterialTheme.typography.titleMedium)
            Caption((listOf(pluralStringResource(Res.plurals.heaters_rooms, rooms.size, rooms.size)) + listOfNotNull(power?.let(::formatPower))).joinToString(" · "))
        }
        if (rooms.size > 1) {
            Caption(stringResource(Res.string.heaters_all))
            HeaterModeChips(
                sharedMode(heaters),
                MAIN_MODES,
                MAIN_MODES.filter { m -> heaters.any { m in it.heaterModes() } },
                heaters.any { it.usable },
            ) { setMode(ctx.hub, ctx.serverId, heaters, it) }
        }
        rooms.forEach { HeaterRoomCard(ctx, it) }
    }
}

/** The screen of a room heated by electric heaters, as the screen of a zone. */
@Composable
fun HeaterRoomScreen(serverId: String, key: String, onBack: () -> Unit) {
    val hub = koinInject<Hub>()
    val all by hub.devices.collectAsState()
    LaunchedEffect(serverId) { hub.followDevices(serverId, everyMs = 15_000) }
    val server = all[serverId] ?: ServerDevices()
    val room = heaterRooms(server).firstOrNull { it.key == key }
    var hours by remember { mutableIntStateOf(Periods.DAY) }
    val r = room?.let { readings(it, server) }
    var history by remember(r?.reader?.id) { mutableStateOf<DeviceHistory?>(null) }
    LaunchedEffect(serverId, r?.reader?.id, hours) {
        val reader = r?.reader ?: return@LaunchedEffect
        history = runCatching { hub.api(serverId)?.deviceHistoryOver(reader.id, hours) }.getOrNull() ?: history
    }
    Scaffold(topBar = {
        FzTopBar(
            room?.name ?: stringResource(Res.string.heaters_title),
            room?.let { pluralStringResource(Res.plurals.heater_room_count, it.heaters.size, it.heaters.size) },
            onBack,
        )
    }) { padding ->
        if (room == null || r == null) {
            if (server.loaded) Muted(stringResource(Res.string.heater_room_not_found), Modifier.padding(top = padding.calculateTopPadding() + 16.dp, start = 16.dp))
            return@Scaffold
        }
        val mode = sharedMode(room.heaters)
        val allowed = commonModes(room.heaters)
        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "now", contentType = "now") {
                SectionCard {
                    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                        Caption(stringResource(Res.string.heater_room_ambient))
                        Text(formatTemp(r.temp), style = TempStyle, fontSize = 64.sp, letterSpacing = (-2).sp)
                        HeaterStatus(room.heaters)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        Tile(stringResource(Res.string.heater_room_power), formatPower(r.power), Modifier.weight(1f))
                        Tile(stringResource(Res.string.heater_room_humidity), r.humidity?.let { stringResource(Res.string.common_percent, it.roundToInt()) } ?: "–", Modifier.weight(1f))
                    }
                }
            }
            item(key = "mode", contentType = "mode") {
                SectionCard {
                    SectionTitle(stringResource(Res.string.heater_room_mode))
                    if (room.heaters.size > 1) Caption(stringResource(Res.string.heater_room_mode_all))
                    if (ClimateHeaterMode.Comfort1 in allowed) Caption(stringResource(Res.string.heater_room_comfort_minus))
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        ClimateHeaterMode.entries.filter { it in allowed }.forEach { m ->
                            HeaterModeChip(m, m == mode, room.heaters.any { it.usable }) { setMode(hub, serverId, room.heaters, it) }
                        }
                    }
                }
            }
            item(key = "heaters", contentType = "heaters") {
                SectionCard {
                    SectionTitle(stringResource(Res.string.heater_room_heaters))
                    if (room.heaters.size > 1) Caption(stringResource(Res.string.heater_room_own))
                    room.heaters.forEach { d ->
                        val s = d.heater()
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Text(d.name, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Caption(listOfNotNull(brandOf(d.source) ?: d.source, s.power?.let(::formatPower)).joinToString(" · "))
                            if (room.heaters.size > 1) {
                                HeaterModeChips(s.mode, d.heaterModes(), d.heaterModes(), d.usable) { setMode(hub, serverId, listOf(d), it) }
                            }
                        }
                    }
                }
            }
            if (r.reader != null) {
                item(key = "history", contentType = "history") {
                    SectionCard {
                        SectionTitle(stringResource(Res.string.heater_room_history))
                        PeriodChips(hours, history?.oldest) { hours = it }
                        history?.series?.get(r.field)?.takeIf { it.size > 1 }?.let {
                            Sparkline(it, mode?.takeIf { m -> m != ClimateHeaterMode.Off }?.color() ?: Fz.colors.heat, Modifier.fillMaxWidth().height(120.dp))
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Tile(label: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier.clip(RoundedCornerShape(16.dp)).background(MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f)).padding(12.dp)) {
        Caption(label)
        Text(value, style = TempStyle, fontSize = 20.sp)
    }
}
