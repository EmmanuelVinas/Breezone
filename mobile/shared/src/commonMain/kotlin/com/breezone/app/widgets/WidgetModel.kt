package com.breezone.app.widgets

import com.breezone.app.data.BreezoneApi
import com.breezone.app.data.CoverPositionMoving
import com.breezone.app.data.CoverPositionState
import com.breezone.app.data.DayColor
import com.breezone.app.data.DeviceActionInput
import com.breezone.app.data.DeviceView
import com.breezone.app.data.LightState
import com.breezone.app.data.TraitIds
import com.breezone.app.data.Zone
import com.breezone.app.data.ZoneCommand
import com.breezone.app.data.logError
import com.breezone.app.resources.*
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.home.fieldResource
import com.breezone.app.ui.home.fieldValue
import com.breezone.app.ui.screens.formatEnergy
import com.breezone.app.ui.screens.formatPower
import com.breezone.app.ui.decimalSeparator
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.datetime.TimeZone
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.getPluralString
import org.jetbrains.compose.resources.getString
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.time.Clock
import kotlin.time.Instant

/** What a widget of the phone's home screen shows: one element of the app. */
@Serializable
enum class WidgetElement {
    /** A light, a plug, a charger or a shutter. */
    Device,
    /** The lights of a room, or of the whole home, switched together. */
    Lights,
    /** The shutters of a room, or of the whole home, moved together. */
    Shutters,
    /** A zone of the air conditioning: temperature, setpoint, on/off. */
    Zone,
    /** The temperature of a zone and its curve over 24 h. */
    ZoneTemperature,
    /** The air quality of a zone. */
    ZoneAir,
    /** A measure of a device kept in history, and its curve over 24 h. */
    Measure,
    Price,
    EnergyNow,
    EnergyToday,
    SolarDays,
    /** One scene, run in a tap. */
    Scene,
    /** The first scenes (the widget of the first versions). */
    Scenes,
}

/** The choice made when a widget is placed. */
@Serializable
data class WidgetConfig(
    val serverId: String,
    /** Null for the widgets placed before the elements: their kind says what they show. */
    val element: WidgetElement? = null,
    val installationId: Long? = null,
    val systemId: Long? = null,
    val zoneId: Long? = null,
    val deviceId: Long? = null,
    /** The room of a group (null with [allLights]: the whole home). */
    val roomId: Long? = null,
    /** A group of the whole home. */
    val allLights: Boolean = false,
    /** The measure of a [WidgetElement.Measure]. */
    val field: String? = null,
    val routineId: Long? = null,
    /** Shown while the server cannot be read. */
    val title: String = "",
)

@Serializable
enum class WidgetTone { Text, Muted, Primary, Solar, Export, Heat, Good, Warning, Bad, Blue, White, Red }

@Serializable
enum class WidgetIcon { Light, Plug, Charger, Shutter, Thermometer, Wind, Scene, Euro, Zap, Sun, Chart }

@Serializable
enum class WidgetButtonKind { Power, Up, Stop, Down, Minus, Plus, Run }

/** What a button of a widget does. */
@Serializable
data class WidgetCommand(
    val deviceIds: List<Long> = emptyList(),
    val trait: String? = null,
    val action: String? = null,
    val params: JsonObject = JsonObject(emptyMap()),
    val zoneOn: Boolean? = null,
    val zoneDelta: Double? = null,
    val routineId: Long? = null,
)

@Serializable
data class WidgetButton(val kind: WidgetButtonKind, val command: WidgetCommand, val on: Boolean = false, val label: String = "")

/** A stretch of the day at one price: the cheapest ones are shown apart. */
@Serializable
data class WidgetStripPart(val weight: Double, val cheap: Boolean)

/** A figure among several (energy now). */
@Serializable
data class WidgetCell(val label: String, val value: String, val tone: WidgetTone = WidgetTone.Text)

/**
 * What a widget shows, the same on Android and iOS: each platform draws it after its own fashion
 * and size.
 */
@Serializable
data class WidgetView(
    val caption: String,
    val value: String? = null,
    val valueTone: WidgetTone = WidgetTone.Text,
    val sub: String? = null,
    val subTone: WidgetTone = WidgetTone.Muted,
    val icon: WidgetIcon? = null,
    /** How far a shutter is closed (0 open, 100 closed), drawn as a window. */
    val closed: Int? = null,
    val curve: List<Double> = emptyList(),
    /** A second curve over the first (the home's consumption over the solar production). */
    val curve2: List<Double> = emptyList(),
    val curveTone: WidgetTone = WidgetTone.Primary,
    /** Powers and energies are drawn from zero; temperatures float above their lowest point. */
    val fromZero: Boolean = false,
    val bars: List<Double> = emptyList(),
    val barsTone: WidgetTone = WidgetTone.Solar,
    val strip: List<WidgetStripPart> = emptyList(),
    /** Colored dots before a short text (the Tempo color of today, then tomorrow). */
    val dots: List<WidgetTone> = emptyList(),
    val dotsText: String? = null,
    val cells: List<WidgetCell> = emptyList(),
    /** All the buttons, when there is room. */
    val buttons: List<WidgetButton> = emptyList(),
    /** The one button kept on the smallest widget. */
    val main: WidgetButton? = null,
)

/** The kind a widget placed before the elements stands for. */
fun WidgetConfig.resolved(legacy: WidgetElement): WidgetConfig = if (element != null) this else copy(
    element = when {
        legacy == WidgetElement.Device && (allLights || roomId != null) -> WidgetElement.Lights
        else -> legacy
    },
)

// ---------------------------------------------------------------------------------------
// Reading
// ---------------------------------------------------------------------------------------

// A shutter the server has not reached yet only has the trait of its kind.
private fun DeviceView.trait(prefix: String) = traits.any { it.startsWith("$prefix@") || (prefix == "cover.position" && it.startsWith("shutter@")) }

private fun DeviceView.cover() = stateAs(CoverPositionState.serializer()) ?: CoverPositionState()

private fun DeviceView.lit() = available && stateAs(LightState.serializer())?.on == true

private fun DeviceView.switchable() = usable && stateAs(LightState.serializer())?.reachable != false

private fun set(on: Boolean) = JsonObject(mapOf("on" to JsonPrimitive(on)))

private fun coverTo(position: Int) = buildJsonObject { put("position", position) }

/** The devices of a group: lights or shutters of a room, or of the whole home. */
internal fun List<DeviceView>.groupOf(config: WidgetConfig, trait: String): List<DeviceView> =
    filter { d -> d.sourceId != null && d.trait(trait) && (config.roomId == null || d.roomId == config.roomId) }.sortedBy { it.position }

/** A device a widget can show: a light, a plug, a charger, a shutter. */
internal fun DeviceView.widgetKind(): WidgetIcon? = when {
    trait("light") -> WidgetIcon.Light
    trait("cover.position") -> WidgetIcon.Shutter
    trait("switch.relay") -> WidgetIcon.Plug
    trait("ev.charger") -> WidgetIcon.Charger
    else -> null
}

private fun Double.short(digits: Int = 1): String {
    val factor = if (digits == 2) 100.0 else 10.0
    return ((this * factor).roundToInt() / factor).toString().replace('.', decimalSeparator())
}

private fun hour(ts: Long): String {
    val t = Instant.fromEpochSeconds(ts).toLocalDateTime(TimeZone.currentSystemDefault())
    return if (t.minute == 0) "${t.hour} h" else "${t.hour} h ${t.minute.toString().padStart(2, '0')}"
}

private fun DayColor.tone() = when (this) {
    DayColor.Blue -> WidgetTone.Blue
    DayColor.White -> WidgetTone.White
    DayColor.Red -> WidgetTone.Red
}

private suspend fun DayColor.label() = getString(
    when (this) {
        DayColor.Blue -> Res.string.tempo_blue
        DayColor.White -> Res.string.tempo_white
        DayColor.Red -> Res.string.tempo_red
    },
)

/** The name of a measure kept in history, outside composition. */
suspend fun widgetFieldName(field: String): String = fieldResource(field)?.let { getString(it) } ?: field.replace('_', ' ')

private suspend fun coverText(s: CoverPositionState): String = when {
    s.moving == CoverPositionMoving.Opening -> getString(Res.string.shutter_opening)
    s.moving == CoverPositionMoving.Closing -> getString(Res.string.shutter_closing)
    s.position <= 0 -> getString(Res.string.shutter_closed)
    s.position >= 100 -> getString(Res.string.shutter_open)
    else -> getString(Res.string.shutter_open_at, s.position)
}

private fun coverButtons(ids: List<Long>, stoppable: Boolean, closed: Boolean): Pair<List<WidgetButton>, WidgetButton> {
    val up = WidgetButton(WidgetButtonKind.Up, WidgetCommand(ids, "cover.position", "set", coverTo(100)))
    val down = WidgetButton(WidgetButtonKind.Down, WidgetCommand(ids, "cover.position", "set", coverTo(0)))
    val stop = WidgetButton(WidgetButtonKind.Stop, WidgetCommand(ids, "cover.position", "stop"))
    return listOfNotNull(up, stop.takeIf { stoppable }, down) to (if (closed) up else down)
}

/** What a widget shows now; null when the element no longer exists. */
suspend fun loadWidget(api: BreezoneApi, config: WidgetConfig): WidgetView? = when (config.element ?: return null) {
    WidgetElement.Device -> {
        val d = api.devices().firstOrNull { it.id == config.deviceId } ?: return null
        deviceView(d)
    }
    WidgetElement.Lights -> {
        val lights = api.devices().groupOf(config, "light")
        val name = config.roomId?.let { id -> runCatching { api.rooms() }.getOrNull()?.firstOrNull { it.id == id }?.name } ?: getString(Res.string.widget_all_lights)
        val lit = lights.count { it.lit() }
        val ids = lights.filter { it.switchable() }.map { it.id }
        val power = WidgetButton(WidgetButtonKind.Power, WidgetCommand(ids, "light", "set", set(lit == 0)), on = lit > 0).takeIf { ids.isNotEmpty() }
        WidgetView(
            caption = getString(Res.string.house_lights),
            value = name,
            sub = getPluralString(Res.plurals.widget_lights_on, lit, lit, lights.size),
            icon = WidgetIcon.Light,
            buttons = listOfNotNull(power),
            main = power,
        )
    }
    WidgetElement.Shutters -> {
        val covers = api.devices().groupOf(config, "cover.position")
        val name = config.roomId?.let { id -> runCatching { api.rooms() }.getOrNull()?.firstOrNull { it.id == id }?.name } ?: getString(Res.string.widget_all_shutters)
        val open = covers.count { it.available && it.cover().position > 0 }
        val usable = covers.filter { it.usable }
        val (buttons, main) = coverButtons(usable.map { it.id }, usable.any { it.cover().stoppable != false }, open == 0)
        val closed = covers.filter { it.available }.map { 100 - it.cover().position.toInt() }.takeIf { it.isNotEmpty() }?.average()?.roundToInt()
        WidgetView(
            caption = getString(Res.string.house_shutters),
            value = name,
            sub = getPluralString(Res.plurals.widget_shutters_open, open, open, covers.size),
            icon = WidgetIcon.Shutter,
            closed = closed ?: 100,
            buttons = if (usable.isEmpty()) emptyList() else buttons,
            main = main.takeIf { usable.isNotEmpty() },
        )
    }
    WidgetElement.Zone -> {
        val zone = zoneOf(api, config) ?: return null
        val minus = WidgetButton(WidgetButtonKind.Minus, WidgetCommand(zoneDelta = -zone.step))
        val plus = WidgetButton(WidgetButtonKind.Plus, WidgetCommand(zoneDelta = zone.step))
        val power = WidgetButton(WidgetButtonKind.Power, WidgetCommand(zoneOn = !zone.on), on = zone.on)
        WidgetView(
            caption = zone.name,
            value = formatTemp(zone.roomTemp),
            valueTone = if (zone.on && zone.demand) WidgetTone.Heat else WidgetTone.Text,
            sub = if (zone.on) getString(Res.string.widget_zone_setpoint, formatTemp(zone.setpoint)) else getString(Res.string.widget_off),
            icon = WidgetIcon.Thermometer,
            buttons = listOf(minus, plus, power),
            main = power,
        )
    }
    WidgetElement.ZoneTemperature -> {
        val zone = zoneOf(api, config) ?: return null
        val history = runCatching { api.history(zone, 24) }.getOrDefault(emptyList()).mapNotNull { it.roomTemp }
        WidgetView(
            caption = getString(Res.string.widget_last_day, zone.name),
            value = formatTemp(zone.roomTemp),
            sub = zone.humidity?.let { getString(Res.string.widget_humidity, it) },
            icon = WidgetIcon.Thermometer,
            curve = history,
            curveTone = WidgetTone.Heat,
        )
    }
    WidgetElement.ZoneAir -> {
        val zone = zoneOf(api, config) ?: return null
        val aq = zone.airQuality
        val (text, tone) = when (aq?.level) {
            "good" -> getString(Res.string.air_quality_good) to WidgetTone.Good
            "regular" -> getString(Res.string.air_quality_regular) to WidgetTone.Warning
            "bad" -> getString(Res.string.air_quality_bad) to WidgetTone.Bad
            else -> getString(Res.string.air_quality_none) to WidgetTone.Muted
        }
        val history = runCatching { api.history(zone, 24) }.getOrDefault(emptyList()).mapNotNull { r -> r.airQuality?.takeIf { it > 0 }?.let { 4.0 - it } }
        WidgetView(
            caption = getString(Res.string.widget_air_of, zone.name),
            value = text,
            valueTone = tone,
            icon = WidgetIcon.Wind,
            curve = history,
            curveTone = WidgetTone.Good,
            fromZero = true,
        )
    }
    WidgetElement.Measure -> {
        val id = config.deviceId ?: return null
        val field = config.field ?: return null
        val device = api.devices().firstOrNull { it.id == id } ?: return null
        val points = runCatching { api.deviceHistory(id, 24, 48) }.getOrNull()?.series?.get(field).orEmpty().mapNotNull { it.getOrNull(1) }
        WidgetView(
            caption = getString(Res.string.widget_measure_of, widgetFieldName(field), device.name),
            value = points.lastOrNull()?.let { fieldValue(field, it) } ?: "—",
            icon = WidgetIcon.Chart,
            curve = points,
            curveTone = if (field == "power" || field.startsWith("energy")) WidgetTone.Solar else WidgetTone.Primary,
            fromZero = field == "power" || field.startsWith("energy") || field in setOf("level", "brightness", "position", "flow"),
        )
    }
    WidgetElement.Price -> priceView(api, config)
    WidgetElement.EnergyNow -> {
        val live = api.energyLive()
        WidgetView(
            caption = getString(Res.string.widget_energy_now),
            icon = WidgetIcon.Zap,
            cells = listOfNotNull(
                live.solar?.takeIf { live.roles.solar }?.let { WidgetCell(getString(Res.string.widget_solar), formatPower(it), WidgetTone.Solar) },
                live.home?.let { WidgetCell(getString(Res.string.widget_home), formatPower(it)) },
                live.grid?.takeIf { live.roles.grid }?.let { g -> WidgetCell(getString(Res.string.widget_grid), (if (g < 0) "−" else "") + formatPower(g), if (g < 0) WidgetTone.Export else WidgetTone.Text) },
                live.battery?.takeIf { live.roles.battery }?.let { WidgetCell(getString(Res.string.widget_battery), formatPower(it)) },
            ),
            sub = getString(Res.string.widget_no_measure).takeIf { live.solar == null && live.home == null && live.grid == null },
        )
    }
    WidgetElement.EnergyToday -> {
        val day = api.energyDay()
        val t = day.totals
        val solar = day.points.map { it.solar ?: 0.0 }
        val home = day.points.map { it.home ?: 0.0 }
        val produced = t.production?.takeIf { it > 0 }
        WidgetView(
            caption = getString(Res.string.widget_energy_today),
            value = formatEnergy(produced ?: t.consumption),
            valueTone = if (produced != null) WidgetTone.Solar else WidgetTone.Text,
            sub = if (produced != null) getString(Res.string.widget_energy_produced_consumed, formatEnergy(t.consumption)) else getString(Res.string.widget_energy_consumed),
            icon = WidgetIcon.Zap,
            curve = if (produced != null) solar else home,
            curve2 = if (produced != null) home else emptyList(),
            curveTone = if (produced != null) WidgetTone.Solar else WidgetTone.Primary,
            fromZero = true,
        )
    }
    WidgetElement.SolarDays -> {
        val days = api.energyDays(7)
        WidgetView(
            caption = getString(Res.string.widget_solar_days),
            value = formatEnergy(days.lastOrNull()?.production),
            valueTone = WidgetTone.Solar,
            icon = WidgetIcon.Sun,
            bars = days.map { it.production ?: 0.0 },
        )
    }
    WidgetElement.Scene -> {
        val r = api.routines().firstOrNull { it.id == config.routineId } ?: return null
        val run = WidgetButton(WidgetButtonKind.Run, WidgetCommand(routineId = r.id), label = r.name)
        WidgetView(caption = getString(Res.string.widget_scene), value = r.name, icon = WidgetIcon.Scene, buttons = listOf(run), main = run)
    }
    WidgetElement.Scenes -> {
        val routines = api.routines().filter { it.enabled }.take(4)
        WidgetView(
            caption = getString(Res.string.widget_scenes),
            icon = WidgetIcon.Scene,
            sub = getString(Res.string.widget_no_scene).takeIf { routines.isEmpty() },
            buttons = routines.map { WidgetButton(WidgetButtonKind.Run, WidgetCommand(routineId = it.id), label = it.name) },
        )
    }
}

private suspend fun zoneOf(api: BreezoneApi, config: WidgetConfig): Zone? =
    api.status().firstOrNull { it.id == config.installationId }?.zones?.firstOrNull { it.systemId == config.systemId && it.zoneId == config.zoneId }

private suspend fun deviceView(d: DeviceView): WidgetView? {
    val kind = d.widgetKind() ?: return null
    val state = d.state ?: JsonObject(emptyMap())
    return when (kind) {
        WidgetIcon.Shutter -> {
            val s = d.cover()
            val (buttons, main) = coverButtons(listOf(d.id), s.stoppable != false, s.position <= 0)
            WidgetView(
                caption = d.name,
                value = "${s.position} %",
                sub = if (d.available) coverText(s) else getString(Res.string.device_unavailable),
                subTone = if (s.moving == CoverPositionMoving.Opening || s.moving == CoverPositionMoving.Closing) WidgetTone.Primary else WidgetTone.Muted,
                icon = WidgetIcon.Shutter,
                closed = 100 - s.position.toInt().coerceIn(0, 100),
                buttons = if (d.usable) buttons else emptyList(),
                main = main.takeIf { d.usable },
            )
        }
        WidgetIcon.Charger -> {
            val power = state["power"]?.let { runCatching { it.jsonPrimitive.content.toDouble() }.getOrNull() }
            val status = when (state["status"]?.jsonPrimitive?.content) {
                "charging" -> getString(Res.string.widget_charger_charging)
                "plugged" -> getString(Res.string.widget_charger_plugged)
                "fault" -> getString(Res.string.widget_charger_fault)
                else -> getString(Res.string.widget_charger_available)
            }
            WidgetView(caption = d.name, value = power?.takeIf { it > 0 }?.let { formatPower(it) } ?: status, sub = status.takeIf { power != null && power > 0 }, subTone = WidgetTone.Primary, icon = WidgetIcon.Charger)
        }
        else -> {
            val on = state["on"]?.jsonPrimitive?.booleanOrNull
            val trait = if (kind == WidgetIcon.Light) "light" else "switch.relay"
            val brightness = if (kind == WidgetIcon.Light) d.stateAs(LightState.serializer())?.brightness else null
            val power = on?.takeIf { d.usable }?.let { WidgetButton(WidgetButtonKind.Power, WidgetCommand(listOf(d.id), trait, "set", set(!it)), on = it) }
            WidgetView(
                caption = "",
                value = d.name,
                sub = when {
                    !d.available -> getString(Res.string.device_unavailable)
                    on == true && brightness != null -> getString(Res.string.widget_on_at, brightness)
                    on == true -> getString(Res.string.widget_on)
                    else -> getString(Res.string.widget_off)
                },
                icon = kind,
                buttons = listOfNotNull(power),
                main = power,
            )
        }
    }
}

private suspend fun priceView(api: BreezoneApi, config: WidgetConfig): WidgetView? {
    val installationId = config.installationId ?: return null
    val price = api.priceToday(installationId)
    val now = price.now
    val currency = if (price.currency == "EUR") "€" else price.currency
    val at = Clock.System.now().epochSeconds
    val current = price.periods.firstOrNull { at >= it.start && at < it.end }
    // The end of the stretch at this price, possibly over several periods.
    val until = current?.let { c ->
        var end = c.end
        price.periods.dropWhile { it !== c }.drop(1).forEach { p -> if (p.start == end && abs(p.price - c.price) < 1e-6) end = p.end }
        end
    }
    val slot = now?.slot?.takeIf { it.isNotBlank() }
    val low = price.periods.minOfOrNull { it.price }
    // Without the color published yet, the tariff still knows the kind of day it is in.
    val today = price.tempo?.let { t -> t.today ?: DayColor.entries.firstOrNull { it.name.lowercase() == now?.profile } }
    val tomorrow = price.tempo?.tomorrow
    return WidgetView(
        caption = getString(Res.string.widget_price),
        value = now?.let { "${it.price.short(2)} $currency" } ?: "—",
        sub = when {
            now == null -> getString(Res.string.widget_no_tariff)
            slot != null && until != null -> getString(Res.string.widget_price_until, slot, hour(until))
            slot != null -> slot
            else -> getString(Res.string.widget_per_kwh)
        },
        icon = WidgetIcon.Euro,
        strip = if (low == null) emptyList() else price.periods.map { WidgetStripPart((it.end - it.start).toDouble(), abs(it.price - low) < 1e-6) },
        dots = listOfNotNull(today?.tone(), tomorrow?.tone()),
        dotsText = when {
            today != null && tomorrow != null -> getString(Res.string.widget_tempo_today_tomorrow, today.label(), tomorrow.label())
            today != null -> today.label()
            else -> null
        },
    )
}

// ---------------------------------------------------------------------------------------
// Acting
// ---------------------------------------------------------------------------------------

/** Does what a button of a widget says. */
suspend fun WidgetCommand.run(api: BreezoneApi, config: WidgetConfig) {
    routineId?.let { val _ = api.runRoutine(it); return }
    if (zoneOn != null || zoneDelta != null) {
        val zone = zoneOf(api, config) ?: return
        val cmd = zoneOn?.let { ZoneCommand(on = it) } ?: zoneDelta?.let { d ->
            val now = zone.setpoint ?: return
            ZoneCommand(setpoint = (now + d).coerceIn(zone.minTemp ?: 15.0, zone.maxTemp ?: 30.0))
        } ?: return
        val _ = api.control(zone, cmd)
        return
    }
    val trait = trait ?: return
    val action = action ?: return
    coroutineScope {
        deviceIds.map { id -> async { runCatching { api.act(id, DeviceActionInput(trait, action, params)) } } }.awaitAll()
    }
}

// ---------------------------------------------------------------------------------------
// Choosing
// ---------------------------------------------------------------------------------------

/** The sections of the list of elements. */
enum class WidgetGroup { Devices, Groups, Measures, Cards, Scenes }

/** The filters of the list of elements. */
enum class WidgetCategory { Climate, Energy, Lights, Shutters, Charging, Scenes, Other }

/** An element a widget can show. */
data class WidgetChoice(
    val key: String,
    val label: String,
    val sub: String,
    val icon: WidgetIcon,
    val group: WidgetGroup,
    val category: WidgetCategory,
    val config: WidgetConfig,
)

/** Everything a widget can show from one server. */
suspend fun widgetChoices(api: BreezoneApi, serverId: String): List<WidgetChoice> = coroutineScope {
    // A part that cannot be read leaves its choices out, not the others.
    suspend fun <T> read(what: String, block: suspend () -> T): T? = runCatching { block() }.onFailure { logError("widget choices: $what", it) }.getOrNull()
    val status = async { read("status") { api.status() }.orEmpty() }
    val devices = async { read("devices") { api.devices() }.orEmpty() }
    val rooms = async { read("rooms") { api.rooms() }.orEmpty() }
    val routines = async { read("routines") { api.routines() }.orEmpty() }
    val charted = async { read("charted") { api.charted() }.orEmpty() }
    val live = async { read("energy") { api.energyLive() } }
    val installations = status.await()
    val all = devices.await().filter { it.sourceId != null }
    val roomName = rooms.await().associate { it.id to it.name }
    val out = mutableListOf<WidgetChoice>()
    fun c(key: String, label: String, sub: String, icon: WidgetIcon, group: WidgetGroup, category: WidgetCategory, config: WidgetConfig) =
        out.add(WidgetChoice(key, label, sub, icon, group, category, config))

    // Devices
    all.sortedBy { it.name }.forEach { d ->
        val kind = d.widgetKind() ?: return@forEach
        val room = d.roomId?.let { roomName[it] }
        val (what, category) = when (kind) {
            WidgetIcon.Light -> getString(Res.string.widget_choice_light) to WidgetCategory.Lights
            WidgetIcon.Shutter -> getString(Res.string.widget_choice_shutter) to WidgetCategory.Shutters
            WidgetIcon.Charger -> getString(Res.string.widget_choice_charger) to WidgetCategory.Charging
            else -> getString(Res.string.widget_choice_plug) to WidgetCategory.Other
        }
        c("d${d.id}", d.name, listOfNotNull(room, what).joinToString(" · "), kind, WidgetGroup.Devices, category, WidgetConfig(serverId, WidgetElement.Device, deviceId = d.id, title = d.name))
    }
    installations.filter { it.controllable }.forEach { i ->
        i.zones.filter { it.controllable }.sortedBy { it.position }.forEach { z ->
            c("z${i.id}-${z.systemId}-${z.zoneId}", z.name, getString(Res.string.widget_choice_zone), WidgetIcon.Thermometer, WidgetGroup.Devices, WidgetCategory.Climate,
                WidgetConfig(serverId, WidgetElement.Zone, installationId = i.id, systemId = z.systemId, zoneId = z.zoneId, title = z.name))
        }
    }
    // Groups
    for ((trait, element, icon, category) in listOf(
        GroupSpec("light", WidgetElement.Lights, WidgetIcon.Light, WidgetCategory.Lights),
        GroupSpec("cover.position", WidgetElement.Shutters, WidgetIcon.Shutter, WidgetCategory.Shutters),
    )) {
        val members = all.filter { d -> d.traits.any { it.startsWith("$trait@") } }
        if (members.size < 2) continue
        val sub = getString(if (element == WidgetElement.Lights) Res.string.widget_choice_lights else Res.string.widget_choice_shutters)
        val whole = getString(if (element == WidgetElement.Lights) Res.string.widget_all_lights else Res.string.widget_all_shutters)
        c("g$trait", whole, sub, icon, WidgetGroup.Groups, category, WidgetConfig(serverId, element, allLights = true, title = whole))
        rooms.await().sortedBy { it.position }.forEach { r ->
            if (members.none { it.roomId == r.id }) return@forEach
            val label = getString(if (element == WidgetElement.Lights) Res.string.widget_lights_of else Res.string.widget_shutters_of, r.name)
            c("g$trait-${r.id}", label, sub, icon, WidgetGroup.Groups, category, WidgetConfig(serverId, element, roomId = r.id, title = r.name))
        }
    }
    // Measures
    installations.forEach { i ->
        i.zones.filter { it.controllable }.sortedBy { it.position }.forEach { z ->
            val base = WidgetConfig(serverId, WidgetElement.ZoneTemperature, installationId = i.id, systemId = z.systemId, zoneId = z.zoneId, title = z.name)
            c("zt${i.id}-${z.systemId}-${z.zoneId}", getString(Res.string.widget_measure_of, getString(Res.string.field_temperature), z.name), getString(Res.string.widget_choice_measure), WidgetIcon.Chart, WidgetGroup.Measures, WidgetCategory.Climate, base)
            if (z.airQuality != null) {
                c("za${i.id}-${z.systemId}-${z.zoneId}", getString(Res.string.widget_air_of, z.name), getString(Res.string.widget_choice_measure), WidgetIcon.Wind, WidgetGroup.Measures, WidgetCategory.Climate, base.copy(element = WidgetElement.ZoneAir))
            }
        }
    }
    charted.await().forEach { ch ->
        val d = all.firstOrNull { it.id == ch.deviceId } ?: return@forEach
        // A state (on, off) has no curve worth a widget: the device itself shows it.
        ch.fields.filter { it != "on" }.forEach { f ->
            val category = if (f == "power" || f.startsWith("energy")) WidgetCategory.Energy else WidgetCategory.Other
            c("m${d.id}-$f", getString(Res.string.widget_measure_of, widgetFieldName(f), d.name), getString(Res.string.widget_choice_measure), WidgetIcon.Chart, WidgetGroup.Measures, category,
                WidgetConfig(serverId, WidgetElement.Measure, deviceId = d.id, field = f, title = d.name))
        }
    }
    // Cards
    installations.forEach { i ->
        val label = if (installations.size > 1) getString(Res.string.widget_price_of, i.name) else getString(Res.string.widget_price_title)
        c("p${i.id}", label, getString(Res.string.widget_choice_price), WidgetIcon.Euro, WidgetGroup.Cards, WidgetCategory.Energy, WidgetConfig(serverId, WidgetElement.Price, installationId = i.id, title = i.name))
    }
    val roles = live.await()?.roles
    if (roles?.any == true) {
        c("en", getString(Res.string.widget_energy_now), getString(Res.string.widget_choice_energy_now), WidgetIcon.Zap, WidgetGroup.Cards, WidgetCategory.Energy, WidgetConfig(serverId, WidgetElement.EnergyNow))
        c("et", getString(Res.string.widget_energy_today), getString(Res.string.widget_choice_energy_today), WidgetIcon.Zap, WidgetGroup.Cards, WidgetCategory.Energy, WidgetConfig(serverId, WidgetElement.EnergyToday))
    }
    if (roles?.solar == true) {
        c("sd", getString(Res.string.widget_solar_days), getString(Res.string.widget_choice_solar_days), WidgetIcon.Sun, WidgetGroup.Cards, WidgetCategory.Energy, WidgetConfig(serverId, WidgetElement.SolarDays))
    }
    // Scenes
    routines.await().filter { it.enabled }.sortedBy { it.name }.forEach { r ->
        c("r${r.id}", r.name, getString(Res.string.widget_choice_scene), WidgetIcon.Scene, WidgetGroup.Scenes, WidgetCategory.Scenes, WidgetConfig(serverId, WidgetElement.Scene, routineId = r.id, title = r.name))
    }
    out
}

private data class GroupSpec(val trait: String, val element: WidgetElement, val icon: WidgetIcon, val category: WidgetCategory)
