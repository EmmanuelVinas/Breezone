package com.breezone.app.ui.screens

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
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilledIconToggleButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.BlockTypes
import com.breezone.app.data.DeviceHistory
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyPowerState
import com.breezone.app.data.Hub
import com.breezone.app.data.MobilePages
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.SwitchRelayState
import com.breezone.app.data.Timer
import com.breezone.app.data.TimerInput
import com.breezone.app.data.TraitIds
import com.breezone.app.data.fixedBlock
import com.breezone.app.resources.*
import com.breezone.app.ui.clock
import com.breezone.app.ui.components.CommandIndicator
import com.breezone.app.ui.components.DeviceGroupCard
import com.breezone.app.ui.components.Sparkline
import com.breezone.app.ui.components.groupByRoom
import com.breezone.app.ui.home.DeviceEntry
import com.breezone.app.ui.home.DeviceKind
import com.breezone.app.ui.home.GenericEntry
import com.breezone.app.ui.home.HomeContext
import com.breezone.app.ui.home.HomeNav
import com.breezone.app.ui.home.PageBoard
import com.breezone.app.ui.home.deviceKind
import com.breezone.app.ui.home.installationDevices
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import com.breezone.app.ui.theme.TempStyle
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** What the page shows, as the chips above its cards choose. */
enum class PlugFilter(val label: StringResource) {
    All(Res.string.plugs_filter_all),
    Plugs(Res.string.plugs_filter_plugs),
    Buttons(Res.string.plugs_filter_buttons),
    Remotes(Res.string.plugs_filter_remotes),
    Vacuums(Res.string.plugs_filter_vacuums),
    Fans(Res.string.plugs_filter_fans),
}

/** The filter of the page, read by its cards; elsewhere (the home) they always show. */
private val LocalPlugFilter = compositionLocalOf { PlugFilter.All }

fun isPlug(d: DeviceView) = d.deviceKind == DeviceKind.Switch

fun isButton(d: DeviceView) = d.has(TraitIds.BUTTON)

fun isCodeRemote(d: DeviceView) = d.has(TraitIds.REMOTE_CODES)

fun isVacuum(d: DeviceView) = d.has(TraitIds.VACUUM)

fun isFan(d: DeviceView) = d.has(TraitIds.FAN)

fun isPlugsDevice(d: DeviceView) = isPlug(d) || isButton(d) || isCodeRemote(d) || isVacuum(d) || isFan(d)

fun isOn(d: DeviceView) = d.available && d.stateAs(SwitchRelayState.serializer())?.on == true

private fun power(d: DeviceView) = if (isOn(d)) d.stateAs(EnergyPowerState.serializer())?.power ?: 0.0 else 0.0

/** Switches the plugs off, but those kept on: a box or a freezer is left alone. */
private fun Hub.turnOff(serverId: String, plugs: List<DeviceView>) {
    plugs.filter { it.usable && isOn(it) && !it.keepOn }.forEach { setRelay(serverId, it, false) }
}

@Composable
private fun shows(f: PlugFilter): Boolean = LocalPlugFilter.current.let { it == PlugFilter.All || it == f }

/** The plugs of the home at a glance: how many are on, what they draw now, and the biggest. */
@Composable
internal fun PlugSummaryCard(ctx: HomeContext) {
    if (!shows(PlugFilter.Plugs)) return
    val plugs = ctx.server.modules.filter(::isPlug)
    if (plugs.isEmpty()) return
    val on = plugs.count(::isOn)
    val total = plugs.sumOf(::power)
    val biggest = plugs.maxByOrNull(::power)?.takeIf { power(it) > 0 }
    DeviceGroupCard(
        stringResource(Res.string.plugs_now),
        pluralStringResource(Res.plurals.plugs_on_of, on, on, plugs.size),
        trailing = {
            TextButton(onClick = { ctx.hub.turnOff(ctx.serverId, plugs) }, enabled = on > 0) { Text(stringResource(Res.string.plugs_off_all)) }
        },
    ) {
        Text(formatPower(total), style = TempStyle)
        if (biggest != null) Muted(stringResource(Res.string.plugs_biggest, "${biggest.name} · ${formatPower(power(biggest))}"))
    }
}

/** The plugs of a room (`null`: without a room), each with its switch. */
@Composable
internal fun PlugRoomCard(ctx: HomeContext, roomId: Long?) {
    if (!shows(PlugFilter.Plugs)) return
    val list = ctx.server.modules.filter { isPlug(it) && it.roomId == roomId }.sortedBy { it.position }
    if (list.isEmpty()) return
    val room = ctx.rooms.firstOrNull { it.id == roomId }
    val on = list.count(::isOn)
    DeviceGroupCard(
        room?.name ?: stringResource(Res.string.room_none),
        pluralStringResource(Res.plurals.plugs_on_of, on, on, list.size),
        trailing = {
            if (on > 0) TextButton(onClick = { ctx.hub.turnOff(ctx.serverId, list) }) { Text(stringResource(Res.string.plugs_off_all)) }
        },
    ) {
        list.forEach { DeviceEntry(it, ctx) }
    }
}

/** The wireless buttons and what was last pressed on each. */
@Composable
internal fun PlugButtonsCard(ctx: HomeContext) {
    if (!shows(PlugFilter.Buttons)) return
    val list = ctx.server.withTrait(TraitIds.BUTTON).filterNot(::isCodeRemote)
    if (list.isEmpty()) return
    DeviceGroupCard(stringResource(Res.string.plugs_buttons), list.size.toString()) {
        list.forEach { DeviceEntry(it, ctx) }
    }
}

/** The remotes driven by codes, each with its learned buttons. */
@Composable
internal fun PlugRemotesCard(ctx: HomeContext) {
    if (!shows(PlugFilter.Remotes)) return
    val list = ctx.server.withTrait(TraitIds.REMOTE_CODES)
    if (list.isEmpty()) return
    DeviceGroupCard(stringResource(Res.string.plugs_remotes), list.size.toString()) {
        list.forEach { GenericEntry(it, ctx) }
    }
}

/** The robot vacuums, for now on this page: their state and controls, as their trait describes them. */
@Composable
internal fun PlugVacuumsCard(ctx: HomeContext) {
    if (!shows(PlugFilter.Vacuums)) return
    val list = ctx.server.withTrait(TraitIds.VACUUM)
    if (list.isEmpty()) return
    DeviceGroupCard(stringResource(Res.string.plugs_vacuums), list.size.toString()) {
        list.forEach { GenericEntry(it, ctx) }
    }
}

/** The fans and air purifiers: on and off, speed, modes, as their trait describes them. */
@Composable
internal fun PlugFansCard(ctx: HomeContext) {
    if (!shows(PlugFilter.Fans)) return
    val list = ctx.server.withTrait(TraitIds.FAN)
    if (list.isEmpty()) return
    DeviceGroupCard(stringResource(Res.string.plugs_fans), list.size.toString()) {
        list.forEach { GenericEntry(it, ctx, detail = true) }
    }
}

@Composable
fun PlugsScreen(serverId: String, installationId: Long?, nav: HomeNav, onBack: (() -> Unit)?) {
    val hub = koinInject<Hub>()
    val data = installationDevices(serverId, installationId)
    val plugs = data.modules.filter(::isPlug)
    val on = plugs.count(::isOn)
    var filter by rememberSaveable { mutableStateOf(PlugFilter.All) }
    CompositionLocalProvider(LocalPlugFilter provides filter) {
        PageBoard(
            serverId = serverId,
            installationId = installationId,
            page = MobilePages.PLUGS,
            title = stringResource(Res.string.kind_switches),
            subtitle = pluralStringResource(Res.plurals.plugs_on_of, on, on, plugs.size),
            onBack = onBack,
            nav = nav,
            generated = { ctx ->
                val all = ctx.server.modules
                buildList {
                    if (all.any(::isPlug)) add(fixedBlock("summary", BlockTypes.PLUG_SUMMARY))
                    groupByRoom(all.filter(::isPlug), ctx.rooms).forEach { (room, _) ->
                        add(fixedBlock("room-${room?.id}", BlockTypes.PLUG_ROOM, config = mapOf("room_id" to (room?.id?.let(::JsonPrimitive) ?: JsonNull))))
                    }
                    if (all.any { isButton(it) && !isCodeRemote(it) }) add(fixedBlock("buttons", BlockTypes.PLUG_BUTTONS))
                    if (all.any(::isCodeRemote)) add(fixedBlock("remotes", BlockTypes.PLUG_REMOTES))
                    if (all.any(::isVacuum)) add(fixedBlock("vacuums", BlockTypes.PLUG_VACUUMS))
                    if (all.any(::isFan)) add(fixedBlock("fans", BlockTypes.PLUG_FANS))
                }
            },
            header = {
                item(key = "filter", contentType = "filter") {
                    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        PlugFilter.entries.forEach { f ->
                            FilterChip(selected = filter == f, onClick = { filter = f }, label = { Text(stringResource(f.label)) })
                        }
                        AssistChip(
                            onClick = { hub.turnOff(serverId, plugs) },
                            enabled = on > 0,
                            label = { Text(stringResource(Res.string.plugs_off_all)) },
                            leadingIcon = { Icon(FzIcons.Power, null, Modifier.size(16.dp)) },
                        )
                    }
                }
                if (data.loaded && data.modules.none(::isPlugsDevice)) item(key = "empty", contentType = "note") { SectionCard { Muted(stringResource(Res.string.plugs_empty)) } }
            },
        )
    }
}

/** What can be plugged in, as the server names it, with its label and icon. */
enum class PlugUsage(val id: String, val label: StringResource, val icon: ImageVector) {
    Light("light", Res.string.plug_usage_light, FzIcons.Lamp),
    Heater("heater", Res.string.plug_usage_heater, FzIcons.Heater),
    Fan("fan", Res.string.plug_usage_fan, FzIcons.Fan),
    Appliance("appliance", Res.string.plug_usage_appliance, FzIcons.WashingMachine),
    Media("media", Res.string.plug_usage_media, FzIcons.Tv),
    Pump("pump", Res.string.plug_usage_pump, FzIcons.Droplets),
    Fridge("fridge", Res.string.plug_usage_fridge, FzIcons.Refrigerator),
    Other("other", Res.string.plug_usage_other, FzIcons.Plug),
}

fun plugIcon(d: DeviceView): ImageVector = PlugUsage.entries.firstOrNull { it.id == d.usage }?.icon ?: FzIcons.Power

fun Hub.setRelay(serverId: String, d: DeviceView, on: Boolean) {
    val p = buildJsonObject { put("on", on) }
    act(serverId, d, "switch.relay", "set", p, optimistic = p)
}

/** Switches a plug; one kept on asks first before going off. */
@Composable
fun rememberRelaySwitch(hub: Hub, serverId: String, d: DeviceView): (Boolean) -> Unit {
    var asking by remember { mutableStateOf(false) }
    if (asking) {
        ConfirmDialog(
            title = stringResource(Res.string.plug_off_confirm_title, d.name),
            confirm = stringResource(Res.string.plug_off_confirm),
            text = stringResource(Res.string.plug_off_confirm_text),
            onConfirm = {
                asking = false
                hub.setRelay(serverId, d, false)
            },
            onDismiss = { asking = false },
        )
    }
    return { on -> if (!on && d.keepOn) asking = true else hub.setRelay(serverId, d, on) }
}

/** The plugs set as favourites, each with its switch. */
@Composable
internal fun FavoritesCard(ctx: HomeContext) {
    val list = ctx.server.modules.filter { it.favorite }.sortedBy { it.position }
    if (list.isEmpty()) return
    DeviceGroupCard(stringResource(Res.string.block_favorites), list.size.toString()) {
        list.forEach { DeviceEntry(it, ctx) }
    }
}

private val AUTO_OFF_CHOICES = listOf(30L, 60, 120, 240, 480, 720)
private val ON_FOR = listOf(30L, 60, 120)

@Composable
private fun minutesText(m: Long) = if (m < 60 || m % 60 != 0L) stringResource(Res.string.plug_minutes, m.toInt()) else stringResource(Res.string.plug_hours, (m / 60).toInt())

private fun relayTimer(deviceId: Long, on: Boolean) = buildJsonObject {
    put("kind", "device")
    put("device_id", deviceId)
    put("trait", "switch.relay")
    put("action", "set")
    putJsonObject("params") { put("on", on) }
}

/** A plug on its own: its switch, a timer, what it draws, and (for an admin) its settings. */
@Composable
fun PlugScreen(serverId: String, deviceId: Long, onBack: () -> Unit) {
    val hub = koinInject<Hub>()
    val all by hub.devices.collectAsState()
    val status by hub.deviceStatus.collectAsState()
    val data = all[serverId] ?: ServerDevices()
    val d = data.devices.firstOrNull { it.id == deviceId }
    LaunchedEffect(serverId) { hub.followDevices(serverId) }
    val room = data.rooms.firstOrNull { it.id == d?.roomId }
    val admin = hub.server(serverId)?.user?.isAdmin == true
    val scope = rememberCoroutineScope()
    var timers by remember { mutableStateOf<List<Timer>>(emptyList()) }
    var timersRead by remember { mutableStateOf(0) }
    LaunchedEffect(serverId, deviceId, timersRead) {
        timers = hub.attempt(serverId) { timers() }.orEmpty().filter { it.deviceId == deviceId }.sortedBy { it.runAt }
    }
    val measures = d?.has(TraitIds.POWER) == true
    var history by remember { mutableStateOf<DeviceHistory?>(null) }
    LaunchedEffect(serverId, deviceId, measures) {
        if (measures) history = hub.attempt(serverId) { deviceHistory(deviceId, 24, 96) }
    }
    val plan: (Long, Boolean) -> Unit = { delay, on ->
        scope.launch {
            hub.attempt(serverId) { createTimer(TimerInput(delay, relayTimer(deviceId, on))) }
            timersRead++
        }
    }
    Scaffold(topBar = {
        FzTopBar(d?.name ?: stringResource(Res.string.kind_switches), listOfNotNull(room?.name, d?.let { brandOf(it.source) }).joinToString(" · "), onBack) {
            CommandIndicator(status["$serverId/$deviceId"], Modifier.padding(end = 16.dp))
        }
    }) { padding ->
        if (d == null) return@Scaffold
        val on = isOn(d)
        val switch = rememberRelaySwitch(hub, serverId, d)
        FzPullRefresh({ hub.reload(serverId) }, Modifier.fillMaxSize(), top = padding.calculateTopPadding()) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                item(key = "main", contentType = "main") {
                    SectionCard {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                            FilledIconToggleButton(checked = on, onCheckedChange = switch, enabled = d.usable, modifier = Modifier.size(72.dp)) {
                                Icon(plugIcon(d), null, Modifier.size(32.dp))
                            }
                            Column(Modifier.weight(1f)) {
                                Text(
                                    when {
                                        !d.available -> stringResource(Res.string.device_unavailable)
                                        on -> stringResource(Res.string.switch_on)
                                        else -> stringResource(Res.string.switch_off)
                                    },
                                    fontWeight = FontWeight.SemiBold,
                                    fontSize = 20.sp,
                                )
                                if (measures) Muted(formatPower(power(d)))
                                if (d.keepOn) Caption(stringResource(Res.string.plug_keep_on))
                                d.autoOff?.let { Caption("${stringResource(Res.string.plug_auto_off)} · ${minutesText(it)}") }
                            }
                        }
                    }
                }
                item(key = "timer", contentType = "timer") {
                    SectionCard {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(FzIcons.Timer, null, Modifier.size(18.dp), tint = Fz.colors.warning)
                            Spacer(Modifier.width(8.dp))
                            Text(stringResource(Res.string.plug_timer), fontWeight = FontWeight.Medium)
                        }
                        timers.forEach { t ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    stringResource(if (t.switchesOn == true) Res.string.plug_on_at else Res.string.plug_off_at, clock(t.runAt)),
                                    modifier = Modifier.weight(1f),
                                )
                                TextButton(onClick = {
                                    scope.launch {
                                        hub.attempt(serverId) { cancelTimer(t.id) }
                                        timersRead++
                                    }
                                }) { Text(stringResource(Res.string.common_cancel)) }
                            }
                        }
                        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            ON_FOR.forEach { m ->
                                AssistChip(
                                    onClick = {
                                        hub.setRelay(serverId, d, true)
                                        plan(m, false)
                                    },
                                    enabled = d.usable,
                                    label = { Text(stringResource(Res.string.plug_on_for, minutesText(m))) },
                                )
                            }
                            if (on) {
                                AssistChip(onClick = { plan(60, false) }, enabled = d.usable, label = { Text(stringResource(Res.string.plug_off_in, minutesText(60))) })
                            }
                        }
                    }
                }
                val points = history?.series?.get("power")
                if (measures && points != null && points.size > 1) {
                    item(key = "power", contentType = "measure") {
                        SectionCard {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(stringResource(Res.string.plug_power), fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f))
                                Text(formatPower(power(d)), fontWeight = FontWeight.SemiBold)
                            }
                            Sparkline(points, Fz.colors.warning, Modifier.fillMaxWidth().height(72.dp))
                        }
                    }
                }
                if (admin) {
                    item(key = "settings", contentType = "settings") {
                        PlugSettings(d) { fields -> scope.launch { hub.updateDevice(serverId, d.id, fields) } }
                    }
                }
            }
        }
    }
}

@Composable
private fun PlugSettings(d: DeviceView, save: (JsonObject) -> Unit) {
    SectionCard {
        Text(stringResource(Res.string.plug_settings), fontWeight = FontWeight.SemiBold)
        Text(stringResource(Res.string.plug_usage_title), fontWeight = FontWeight.Medium)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PlugUsage.entries.forEach { u ->
                val selected = d.usage == u.id
                FilterChip(
                    selected = selected,
                    onClick = { save(buildJsonObject { if (selected) put("usage", JsonNull) else put("usage", u.id) }) },
                    label = { Text(stringResource(u.label)) },
                    leadingIcon = { Icon(u.icon, null, Modifier.size(16.dp)) },
                )
            }
        }
        Caption(stringResource(Res.string.plug_usage_hint))
        Spacer(Modifier.height(8.dp))
        Text(stringResource(Res.string.plug_auto_off), fontWeight = FontWeight.Medium)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = d.autoOff == null, onClick = { save(buildJsonObject { put("auto_off", JsonNull) }) }, label = { Text(stringResource(Res.string.plug_auto_off_never)) })
            AUTO_OFF_CHOICES.forEach { m ->
                FilterChip(selected = d.autoOff == m, onClick = { save(buildJsonObject { put("auto_off", m) }) }, label = { Text(minutesText(m)) })
            }
        }
        Caption(stringResource(Res.string.plug_auto_off_hint))
        Spacer(Modifier.height(8.dp))
        SettingSwitch(FzIcons.Lock, stringResource(Res.string.plug_keep_on), stringResource(Res.string.plug_keep_on_hint), d.keepOn) { v -> save(buildJsonObject { put("keep_on", v) }) }
        SettingSwitch(FzIcons.Star, stringResource(Res.string.plug_favorite), stringResource(Res.string.plug_favorite_hint), d.favorite) { v -> save(buildJsonObject { put("favorite", v) }) }
    }
}

@Composable
internal fun SettingSwitch(icon: ImageVector, title: String, hint: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Icon(icon, null, Modifier.size(18.dp), tint = Fz.colors.muted)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(title, fontWeight = FontWeight.Medium)
            Caption(hint)
        }
        Switch(checked = checked, onCheckedChange = onChange)
    }
}
