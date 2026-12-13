package com.breezone.app.ui.screens

import com.breezone.app.ui.home.installationDevices
import com.breezone.app.data.BlockTypes
import com.breezone.app.data.MobilePages
import com.breezone.app.data.fixedBlock
import com.breezone.app.ui.home.HomeNav
import com.breezone.app.ui.home.PageBoard
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.BreezoneApi
import com.breezone.app.data.ChargerShown
import com.breezone.app.data.ChargingView
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyDay
import com.breezone.app.data.EnergyLive
import com.breezone.app.data.EnergyPowerState
import com.breezone.app.data.EvChargerState
import com.breezone.app.data.EvChargerStatus
import com.breezone.app.data.Hub
import com.breezone.app.data.Periods
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.SolarForecastState
import com.breezone.app.data.SolarInverterState
import com.breezone.app.data.SolarPanelState
import com.breezone.app.data.SurplusView
import com.breezone.app.data.TraitIds
import com.breezone.app.data.shown
import com.breezone.app.resources.*
import com.breezone.app.ui.components.CommandIndicator
import com.breezone.app.ui.components.DeviceGroupCard
import com.breezone.app.ui.components.FzSlider
import com.breezone.app.ui.components.IconBadge
import com.breezone.app.ui.components.PeriodChips
import com.breezone.app.ui.components.PowerDayChart
import com.breezone.app.ui.components.PowerSeries
import com.breezone.app.ui.components.Sparkline
import com.breezone.app.ui.decimalSeparator
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.time.Clock
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.datetime.TimeZone
import kotlinx.datetime.atStartOfDayIn
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** "2,4 kW" or "640 W". */
fun formatPower(watts: Double?): String {
    if (watts == null) return "–"
    val w = abs(watts)
    return if (w >= 1000) "${((w / 100).roundToInt() / 10.0).toString().replace('.', decimalSeparator())} kW" else "${w.roundToInt()} W"
}

/** "18,2 kWh". */
fun formatEnergy(kwh: Double?): String {
    if (kwh == null) return "–"
    val v = if (kwh >= 100) kwh.roundToInt().toString() else ((kwh * 10).roundToInt() / 10.0).toString().replace('.', decimalSeparator())
    return "$v kWh"
}

/** Reads the energy of the home now (every 5 s) and of today (every minute) while shown. */
@Composable
internal fun rememberEnergy(hub: Hub, serverId: String): Pair<EnergyLive?, EnergyDay?> {
    var live by remember { mutableStateOf<EnergyLive?>(null) }
    var day by remember { mutableStateOf<EnergyDay?>(null) }
    LaunchedEffect(serverId) {
        var n = 0
        while (true) {
            val api = hub.api(serverId)
            runCatching { api?.energyLive() }.getOrNull()?.let { live = it }
            if (n % 12 == 0) runCatching { api?.energyDay() }.getOrNull()?.let { day = it }
            n++
            delay(5_000)
        }
    }
    return live to day
}

@Composable
internal fun Stat(label: String, value: String, color: Color = MaterialTheme.colorScheme.onSurface, modifier: Modifier = Modifier) {
    Column(modifier) {
        Caption(label)
        Text(value, fontWeight = FontWeight.SemiBold, color = color)
    }
}

@Composable
fun EnergyScreen(serverId: String, installationId: Long?, nav: HomeNav, onBack: (() -> Unit)? = null) {
    val hub = koinInject<Hub>()
    val (live, _) = rememberEnergy(hub, serverId)
    PageBoard(
        serverId = serverId,
        installationId = installationId,
        page = MobilePages.ENERGY,
        readsEnergy = true,
        title = stringResource(Res.string.house_energy),
        subtitle = null,
        onBack = onBack,
        nav = nav,
        everyMs = 10_000,
        generated = { ctx ->
            if (ctx.live?.roles?.any != true) emptyList()
            else listOfNotNull(
                fixedBlock("now", BlockTypes.ENERGY_FLOW),
                fixedBlock("history", BlockTypes.ENERGY_BARS),
                fixedBlock("uses", BlockTypes.ENERGY_BREAKDOWN).takeIf { ctx.live.hasUses() },
            )
        },
        header = {
            if (live?.linky == "grid" && live.grid == null) item(key = "linky", contentType = "note") { SectionCard { Muted(stringResource(Res.string.energy_linky_only)) } }
            else if (live != null && !live.roles.any) item(key = "empty", contentType = "note") { SectionCard { Muted(stringResource(Res.string.energy_empty)) } }
        },
    )
}

/** The day's curves of solar and home, with what was made, used and drawn. */
@Composable
internal fun EnergyTodayCard(day: EnergyDay) {
    val sun = Fz.colors.warning
    val t = day.totals
    val start = day.points.firstOrNull()?.ts ?: 0L
    SectionCard {
        SectionTitle(stringResource(Res.string.energy_today))
        PowerDayChart(
            listOf(
                PowerSeries(day.points.mapNotNull { p -> p.solar?.let { p.ts to it } }, sun, area = true),
                PowerSeries(day.points.mapNotNull { p -> p.home?.let { p.ts to it } }, MaterialTheme.colorScheme.onSurface, area = false),
            ),
            start,
            Modifier.fillMaxWidth().height(170.dp),
        )
        Row(Modifier.fillMaxWidth()) {
            if (t.production != null) Stat(stringResource(Res.string.energy_produced), formatEnergy(t.production), sun, Modifier.weight(1f))
            Stat(stringResource(Res.string.energy_consumed), formatEnergy(t.consumption), modifier = Modifier.weight(1f))
            if (t.production != null && t.production > 0 && t.selfConsumed != null) {
                Stat(stringResource(Res.string.energy_self), stringResource(Res.string.common_percent, (t.selfConsumed / t.production * 100).roundToInt()), MaterialTheme.colorScheme.primary, Modifier.weight(1f))
            } else if (t.imported != null) {
                Stat(stringResource(Res.string.energy_imported), formatEnergy(t.imported), modifier = Modifier.weight(1f))
            }
        }
    }
}

internal fun EnergyLive.hasUses() = consumers.any { (it.power ?: 0.0) > 0 && it.measuredAt == null } || (other ?: 0.0) > 0

/** What uses the power now, by measure, and what no measure accounts for. */
@Composable
internal fun EnergyUsesCard(live: EnergyLive) {
    // A power told late is not a use of now: « Autres usages » already holds what it uses now.
    val consumers = live.consumers.filter { (it.power ?: 0.0) > 0 && it.measuredAt == null }
    DeviceGroupCard(stringResource(Res.string.energy_uses), null) {
        val other = stringResource(Res.string.energy_other)
        (consumers.map { it.name to (it.power ?: 0.0) } + listOfNotNull(live.other?.takeIf { it > 0 }?.let { other to it })).forEach { (name, w) ->
            Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(name, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(formatPower(w), fontWeight = FontWeight.Medium)
            }
        }
    }
}

@Composable
fun SolarScreen(serverId: String, installationId: Long?, nav: HomeNav, onBack: (() -> Unit)? = null) {
    PageBoard(
        serverId = serverId,
        installationId = installationId,
        page = MobilePages.SOLAR,
        title = stringResource(Res.string.house_solar),
        subtitle = null,
        onBack = onBack,
        nav = nav,
        everyMs = 10_000,
        generated = { ctx ->
            val inverters = ctx.server.withTrait(TraitIds.INVERTER)
            val sun = ctx.server.withTrait(TraitIds.FORECAST).firstOrNull()
            listOfNotNull(
                fixedBlock("now", BlockTypes.SOLAR_TODAY).takeIf { inverters.isNotEmpty() || sun == null },
                fixedBlock("forecast", BlockTypes.SOLAR_FORECAST).takeIf { sun != null },
                fixedBlock("panels", BlockTypes.SOLAR_PANELS).takeIf { inverters.isNotEmpty() },
                fixedBlock("surplus", BlockTypes.ENERGY_SURPLUS),
            )
        },
    )
}

/** The power a forecast device expects along today and tomorrow, read again every 10 minutes. */
@Composable
internal fun rememberSolarForecast(hub: Hub, serverId: String, deviceId: Long?): List<Pair<Long, Double>> {
    var points by remember(serverId, deviceId) { mutableStateOf(emptyList<Pair<Long, Double>>()) }
    LaunchedEffect(serverId, deviceId) {
        if (deviceId == null) return@LaunchedEffect
        while (true) {
            runCatching { hub.api(serverId)?.deviceForecast(deviceId) }.getOrNull()?.let { f ->
                points = f.series["power"].orEmpty().mapNotNull { p -> if (p.size >= 2) p[0].toLong() to p[1] else null }
            }
            delay(600_000)
        }
    }
    return points
}

/** The points of a curve within the day that starts at [dayStart]. */
private fun List<Pair<Long, Double>>.within(dayStart: Long) = filter { it.first in dayStart..dayStart + 86_400 }

/** What the panels make now, and their curve of the day, beside the forecast when there is one. */
@Composable
internal fun SolarNowCard(live: EnergyLive?, day: EnergyDay?, inverters: List<DeviceView>, forecast: List<Pair<Long, Double>> = emptyList()) {
    val sun = Fz.colors.warning
    SectionCard {
        Caption(stringResource(Res.string.solar_now))
        Text(formatPower(live?.solar ?: inverters.sumOf { it.stateAs(EnergyPowerState.serializer())?.power ?: 0.0 }), fontSize = 40.sp, fontWeight = FontWeight.SemiBold, color = sun)
        day?.totals?.production?.let { Caption(stringResource(Res.string.solar_today, formatEnergy(it))) }
        if (day != null) {
            val start = day.points.firstOrNull()?.ts ?: 0L
            PowerDayChart(
                listOf(
                    PowerSeries(day.points.mapNotNull { p -> p.solar?.let { p.ts to it } }, sun, area = true),
                    PowerSeries(forecast.within(start), sun, area = false, dashed = true),
                ),
                start,
                Modifier.fillMaxWidth().height(150.dp),
            )
        }
    }
}

/** What a forecast (Forecast.Solar) expects today and tomorrow, and its curve of the day. */
@Composable
internal fun SolarForecastCard(device: DeviceView, forecast: List<Pair<Long, Double>>, day: EnergyDay?) {
    val sun = Fz.colors.warning
    val s = device.stateAs(SolarForecastState.serializer())
    SectionCard {
        Caption(stringResource(Res.string.solar_forecast_title))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            ForecastFigure(stringResource(Res.string.solar_forecast_today), formatEnergy(s?.energyToday), Modifier.weight(1f))
            ForecastFigure(stringResource(Res.string.solar_forecast_remaining), formatEnergy(s?.energyRemaining), Modifier.weight(1f))
            ForecastFigure(stringResource(Res.string.solar_forecast_tomorrow), formatEnergy(s?.energyTomorrow), Modifier.weight(1f))
        }
        val start = day?.points?.firstOrNull()?.ts ?: startOfToday()
        val today = forecast.within(start)
        if (today.size >= 2) {
            PowerDayChart(listOf(PowerSeries(today, sun, area = true, dashed = true)), start, Modifier.fillMaxWidth().height(130.dp))
        }
    }
}

/** The devices on the solar surplus, read again every 10 s while the screen shows. */
@Composable
internal fun rememberSurplus(hub: Hub, serverId: String): SurplusView? {
    var view by remember { mutableStateOf<SurplusView?>(null) }
    LaunchedEffect(serverId) {
        while (true) {
            runCatching { hub.api(serverId)?.surplus() }.getOrNull()?.let { view = it }
            delay(10_000)
        }
    }
    return view
}

/** The devices automations put on the solar surplus, in the order it is shared: read only. */
@Composable
internal fun SurplusCard(view: SurplusView) {
    val sun = Fz.colors.warning
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Icon(FzIcons.Sun, null, Modifier.size(18.dp), tint = sun)
            Text(stringResource(Res.string.surplus_title), fontWeight = FontWeight.SemiBold)
        }
        val export = view.export?.takeIf { it > 0 }
        Caption(if (export != null) stringResource(Res.string.surplus_export, formatPower(export)) else stringResource(Res.string.surplus_order))
        view.loads.forEachIndexed { i, l ->
            val icon = when (l.kind) {
                "charger" -> FzIcons.PlugZap
                "climate" -> FzIcons.Thermometer
                else -> FzIcons.Power
            }
            val active = l.status?.state == "solar" || l.status?.state == "guarantee"
            val setpoint = l.setpoint?.let { if (it % 1.0 == 0.0) it.roundToInt().toString() else it.toString().replace('.', decimalSeparator()) }
            val details = listOfNotNull(
                l.automation?.let { stringResource(Res.string.surplus_rule, it) },
                setpoint?.takeIf { l.mode == "heat" }?.let { stringResource(Res.string.surplus_heats, it) },
                setpoint?.takeIf { l.mode == "cool" }?.let { stringResource(Res.string.surplus_cools, it) },
                l.power?.takeIf { it > 0 }?.let(::formatPower),
            ).joinToString(" · ")
            Row(Modifier.fillMaxWidth().padding(top = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Box(Modifier.size(24.dp).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(7.dp)), contentAlignment = Alignment.Center) {
                    Text("${l.priority ?: (i + 1)}", fontSize = 11.sp, color = Fz.colors.muted)
                }
                Icon(icon, null, Modifier.size(16.dp), tint = if (active) sun else Fz.colors.muted)
                Column(Modifier.weight(1f)) {
                    Text(l.name, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                    if (details.isNotEmpty()) Caption(details)
                    l.status?.text?.takeIf { it.isNotEmpty() }?.let { Caption(it, color = if (active) sun else Fz.colors.muted) }
                }
            }
        }
        Caption(stringResource(Res.string.surplus_note), Modifier.padding(top = 10.dp))
    }
}

@Composable
private fun ForecastFigure(label: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier) {
        Caption(label)
        Text(value, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
}

private fun startOfToday(): Long {
    val zone = TimeZone.currentSystemDefault()
    return Clock.System.now().toLocalDateTime(zone).date.atStartOfDayIn(zone).epochSeconds
}

/** A micro-inverter and its panels, each with what it makes now and today. */
@Composable
internal fun InverterCard(inv: DeviceView, panels: List<DeviceView>) {
    val sun = Fz.colors.warning
    val s = inv.stateAs(SolarInverterState.serializer())
    val power = inv.stateAs(EnergyPowerState.serializer())?.power
    val mine = panels.filter { p -> p.stateAs(SolarPanelState.serializer())?.inverter == inv.reference.toString().trim('"') || panels.size == (s?.panels ?: -1L).toInt() }
    DeviceGroupCard(inv.name, listOfNotNull(power?.let(::formatPower), s?.energyToday?.let { stringResource(Res.string.solar_today, formatEnergy(it)) }).joinToString(" · ")) {
        (mine.ifEmpty { panels }).forEach { p ->
            val ps = p.stateAs(SolarPanelState.serializer())
            Row(Modifier.fillMaxWidth().padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                IconBadge(FzIcons.Sun, sun, active = (ps?.power ?: 0.0) > 0, size = 34.dp)
                Spacer(Modifier.width(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(p.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    ps?.energyToday?.let { Caption(stringResource(Res.string.solar_today, formatEnergy(it))) }
                }
                Text(formatPower(ps?.power), fontWeight = FontWeight.Medium)
            }
        }
        if (s?.temperature != null) Caption(stringResource(Res.string.solar_temperature, s.temperature.roundToInt()))
    }
}

@Composable
fun chargerLabel(shown: ChargerShown): String = stringResource(
    when (shown) {
        ChargerShown.Charging -> Res.string.charger_charging
        ChargerShown.Fault -> Res.string.charger_fault
        ChargerShown.Paused -> Res.string.charger_paused
        ChargerShown.Plugged -> Res.string.charger_plugged
        ChargerShown.Available -> Res.string.charger_available
    },
)

/**
 * A charger as its page shows it: what it does now, its plan and profile, its power over time and
 * its settings (the block of the charging page).
 */
@Composable
internal fun ChargerPanel(serverId: String, charger: DeviceView, onProfiles: (() -> Unit)?) {
    val hub = koinInject<Hub>()
    val plan = rememberCharging(hub, serverId, charger.id)
    var chargeNow by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val change: (suspend BreezoneApi.() -> ChargingView) -> Unit = { call ->
        scope.launch { hub.changeCharging(serverId, call)?.let { plan.value = it } }
    }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    val s = charger.stateAs(EvChargerState.serializer()) ?: EvChargerState()
                    val act: (String, JsonObject, JsonObject?) -> Unit = { action, params, optimistic -> hub.act(serverId, charger, "ev.charger", action, params, optimistic) }
                    val view = plan.value
                    run {
                        ChargerHero(
                            serverId,
                            charger,
                            onChargeNow = { chargeNow = true }.takeIf { view?.canControl == true && view.now == null },
                            planned = view?.now != null,
                        )
                    }
                    if (view != null) {
                        PlanCard(view) { change { cancelChargeNow(charger.id) } }
                        run {
                            val admin = hub.api(serverId)?.user?.isAdmin == true
                            ProfileCard(view, onManage = onProfiles.takeIf { admin })
                        }
                    }
                    ChargerPowerCard(serverId, charger)
                    run {
                        SectionCard {
                            SectionTitle(stringResource(Res.string.charger_settings))
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Column(Modifier.weight(1f)) {
                                    Text(stringResource(Res.string.charger_auto_limit))
                                    Caption(stringResource(Res.string.charger_auto_limit_hint))
                                }
                                Switch(checked = s.autoLimit == true, enabled = charger.usable, onCheckedChange = { on ->
                                    act("set_auto_limit", buildJsonObject { put("on", on) }, buildJsonObject { put("auto_limit", on) })
                                })
                            }
                            if (s.autoLimit != null && view != null) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text(stringResource(Res.string.charger_takes_current))
                                        Caption(stringResource(Res.string.charger_takes_current_hint))
                                    }
                                    Switch(checked = view.takesCurrent, enabled = view.canControl, onCheckedChange = { on ->
                                        change { setTakesCurrent(charger.id, on) }
                                    })
                                }
                            }
                            val min = (s.limitMin ?: 6).toFloat()
                            val max = (s.limitMax ?: 32).toFloat().coerceAtLeast(min + 1)
                            if (s.autoLimit != true) {
                                Row {
                                    Text(stringResource(Res.string.charger_limit), modifier = Modifier.weight(1f))
                                    Text(stringResource(Res.string.charger_amps, (s.limit ?: min.toLong()).toInt()), fontWeight = FontWeight.Medium)
                                }
                                FzSlider(
                                    value = (s.limit ?: min.toLong()).toFloat(),
                                    onCommit = { v -> act("set_limit", buildJsonObject { put("limit", v.roundToInt()) }, buildJsonObject { put("limit", v.roundToInt()) }) },
                                    range = min..max,
                                    enabled = charger.usable,
                                    colors = SliderDefaults.colors(),
                                )
                            }
                            if (s.timer != null) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text(stringResource(Res.string.charger_timer))
                                        Caption(stringResource(Res.string.charger_timer_hint))
                                    }
                                    Switch(checked = s.timer == true, enabled = charger.usable, onCheckedChange = { on ->
                                        act("set_timer", buildJsonObject { put("on", on) }, buildJsonObject { put("timer", on) })
                                    })
                                }
                            }
                            if (s.powerSchedule != null) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Column(Modifier.weight(1f)) {
                                        Text(stringResource(Res.string.charger_power_schedule))
                                        Caption(stringResource(Res.string.charger_power_schedule_hint))
                                    }
                                    Switch(checked = s.powerSchedule == true, enabled = charger.usable, onCheckedChange = { on ->
                                        act("set_power_schedule", buildJsonObject { put("on", on) }, buildJsonObject { put("power_schedule", on) })
                                    })
                                }
                            }
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(stringResource(Res.string.charger_locked), modifier = Modifier.weight(1f))
                                Switch(checked = s.locked, enabled = charger.usable, onCheckedChange = { locked ->
                                    act("lock", buildJsonObject { put("locked", locked) }, buildJsonObject { put("locked", locked) })
                                })
                            }
                        }
                    }

    }
    if (chargeNow) {
        ChargeNowSheet(charger, onDismiss = { chargeNow = false }) { input ->
            chargeNow = false
            change { chargeNow(charger.id, input) }
        }
    }
}

@Composable
fun ChargingScreen(serverId: String, installationId: Long?, nav: HomeNav, onBack: (() -> Unit)? = null) {
    val hub = koinInject<Hub>()
    val status by hub.deviceStatus.collectAsState()
    val data = installationDevices(serverId, installationId)
    val charger: DeviceView? = data.withTrait(TraitIds.CHARGER).firstOrNull()
    PageBoard(
        serverId = serverId,
        installationId = installationId,
        page = MobilePages.CHARGING,
        title = stringResource(Res.string.house_charging),
        subtitle = charger?.name,
        onBack = onBack,
        nav = nav,
        generated = { ctx -> ctx.server.withTrait(TraitIds.CHARGER).map { fixedBlock("charger-${it.id}", BlockTypes.CHARGER_PAGE, config = mapOf("device_id" to JsonPrimitive(it.id))) } },
        actions = { charger?.let { CommandIndicator(status["$serverId/${it.id}"], Modifier.padding(end = 4.dp)) } },
        header = { if (data.loaded && charger == null) item(key = "empty", contentType = "note") { SectionCard { Muted(stringResource(Res.string.charging_empty)) } } },
    )
}

/** A charger now: what it does, the power it draws, its goal, and pause or start. */
@Composable
internal fun ChargerHero(serverId: String, charger: DeviceView, onChargeNow: (() -> Unit)? = null, planned: Boolean = false) {
    val hub = koinInject<Hub>()
    val s = charger.stateAs(EvChargerState.serializer()) ?: EvChargerState()
    val power = charger.stateAs(EnergyPowerState.serializer())?.power
    val act: (String, JsonObject, JsonObject?) -> Unit = { action, params, optimistic -> hub.act(serverId, charger, "ev.charger", action, params, optimistic) }
    val charging = s.status == EvChargerStatus.Charging
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconBadge(FzIcons.PlugZap, MaterialTheme.colorScheme.primary, active = charging, size = 48.dp)
            Spacer(Modifier.width(12.dp))
            Column {
                Text(chargerLabel(s.shown), style = MaterialTheme.typography.titleMedium)
                if (s.vehicle == true && s.sessionSecs > 0) Caption(stringResource(Res.string.charger_session, formatEnergy(s.sessionEnergy), s.sessionSecs.toInt() / 3600, s.sessionSecs.toInt() % 3600 / 60))
            }
        }
        Text(
            formatPower(power ?: 0.0),
            fontSize = 48.sp,
            fontWeight = FontWeight.SemiBold,
            color = if (charging) MaterialTheme.colorScheme.primary else Fz.colors.muted,
            modifier = Modifier.align(Alignment.CenterHorizontally),
        )
        s.energyGoal?.let { goal ->
            Box(Modifier.fillMaxWidth().height(10.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceVariant)) {
                Box(Modifier.fillMaxHeight().fillMaxWidth((s.sessionEnergy / goal).toFloat().coerceIn(0f, 1f)).clip(CircleShape).background(MaterialTheme.colorScheme.primary))
            }
            Caption(stringResource(Res.string.charger_goal, formatEnergy(goal)))
        }
        if (s.vehicle == true) {
            // What is shown decides: a paused charger may still say « charging » at 0 W.
            if (s.shown == ChargerShown.Charging) {
                OutlinedButton(
                    onClick = { act("stop", JsonObject(emptyMap()), buildJsonObject { put("paused", true) }) },
                    enabled = charger.usable,
                    shape = Fz.shapes.button,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(stringResource(Res.string.charger_pause)) }
            } else if (planned) {
                // A charge asked now: its own card says it and calls it off.
            } else if (onChargeNow != null) {
                Button(onClick = onChargeNow, enabled = charger.usable, shape = Fz.shapes.button, modifier = Modifier.fillMaxWidth()) {
                    Icon(FzIcons.Zap, null, Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(stringResource(Res.string.charging_now))
                }
            } else {
                Button(
                    onClick = { act("start", JsonObject(emptyMap()), buildJsonObject { put("paused", false) }) },
                    enabled = charger.usable,
                    shape = Fz.shapes.button,
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(stringResource(Res.string.charger_start)) }
            }
        }
    }
}

/** The power a charger drew over a period (none until it has a history). */
@Composable
internal fun ChargerPowerCard(serverId: String, charger: DeviceView) {
    val hub = koinInject<Hub>()
    var history by remember { mutableStateOf<List<List<Double>>>(emptyList()) }
    var oldest by remember { mutableStateOf<Long?>(null) }
    var hours by remember { mutableIntStateOf(Periods.DAY) }
    LaunchedEffect(serverId, charger.id, hours) {
        val read = runCatching { hub.api(serverId)?.deviceHistoryOver(charger.id, hours) }.getOrNull() ?: return@LaunchedEffect
        history = read.series["power"].orEmpty()
        oldest = read.oldest
    }
    if (history.size < 2) return
    SectionCard {
        SectionTitle(stringResource(Res.string.charger_power))
        PeriodChips(hours, oldest) { hours = it }
        Sparkline(history, MaterialTheme.colorScheme.primary, Modifier.fillMaxWidth().height(72.dp))
    }
}
