package com.breezone.app.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.breezone.app.data.BlockTypes
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyPowerState
import com.breezone.app.data.Hub
import com.breezone.app.data.MobilePages
import com.breezone.app.data.SwitchRelayState
import com.breezone.app.data.TraitIds
import com.breezone.app.data.fixedBlock
import com.breezone.app.resources.*
import com.breezone.app.ui.components.DeviceGroupCard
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
import com.breezone.app.ui.theme.TempStyle
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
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
}

/** The filter of the page, read by its cards; elsewhere (the home) they always show. */
private val LocalPlugFilter = compositionLocalOf { PlugFilter.All }

fun isPlug(d: DeviceView) = d.deviceKind == DeviceKind.Switch

fun isButton(d: DeviceView) = d.has(TraitIds.BUTTON)

fun isCodeRemote(d: DeviceView) = d.has(TraitIds.REMOTE_CODES)

fun isPlugsDevice(d: DeviceView) = isPlug(d) || isButton(d) || isCodeRemote(d)

fun isOn(d: DeviceView) = d.available && d.stateAs(SwitchRelayState.serializer())?.on == true

private fun power(d: DeviceView) = if (isOn(d)) d.stateAs(EnergyPowerState.serializer())?.power ?: 0.0 else 0.0

private fun Hub.turnOff(serverId: String, plugs: List<DeviceView>) {
    val off = buildJsonObject { put("on", false) }
    plugs.filter { it.usable && isOn(it) }.forEach { act(serverId, it, "switch.relay", "set", off, optimistic = off) }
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
