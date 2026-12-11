package com.breezone.app.ui.home

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.DeviceView
import com.breezone.app.resources.Res
import com.breezone.app.resources.mesh_add
import com.breezone.app.resources.mesh_add_failed
import com.breezone.app.resources.mesh_add_failed_pin
import com.breezone.app.resources.mesh_add_failed_zwave
import com.breezone.app.resources.mesh_add_hint
import com.breezone.app.resources.mesh_add_hint_zwave
import com.breezone.app.resources.mesh_add_matter
import com.breezone.app.resources.mesh_add_running
import com.breezone.app.resources.mesh_add_running_zwave
import com.breezone.app.resources.mesh_add_zwave
import com.breezone.app.resources.mesh_border_router
import com.breezone.app.resources.mesh_code
import com.breezone.app.resources.mesh_controller_zwave
import com.breezone.app.resources.mesh_coordinator
import com.breezone.app.resources.mesh_not_yet
import com.breezone.app.resources.mesh_other
import com.breezone.app.resources.mesh_ping
import com.breezone.app.resources.mesh_refresh
import com.breezone.app.resources.mesh_relay
import com.breezone.app.resources.mesh_remove
import com.breezone.app.resources.mesh_remove_confirm
import com.breezone.app.resources.mesh_remove_confirm_zwave
import com.breezone.app.resources.mesh_remove_text
import com.breezone.app.resources.mesh_remove_text_zwave
import com.breezone.app.resources.mesh_remove_text_zwave_offline
import com.breezone.app.resources.mesh_remove_zwave
import com.breezone.app.resources.mesh_scanned
import com.breezone.app.resources.mesh_scanning
import com.breezone.app.resources.mesh_signal_medium
import com.breezone.app.resources.mesh_signal_strong
import com.breezone.app.resources.mesh_signal_unknown
import com.breezone.app.resources.mesh_signal_weak
import com.breezone.app.resources.mesh_title
import com.breezone.app.resources.mesh_unreachable
import com.breezone.app.resources.mesh_via
import com.breezone.app.resources.mesh_wifi_access_point
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.relativeTime
import com.breezone.app.ui.screens.ConfirmDialog
import com.breezone.app.ui.theme.Fz
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.longOrNull
import org.jetbrains.compose.resources.stringResource

/** A node of the mesh a gateway tells (`network.mesh@1`): identifiers only, the names are those of the devices. */
data class MeshNode(val id: String, val ref: String?, val role: String, val network: String?, val online: Boolean)

data class MeshLink(val source: String, val target: String, val strength: String?)

/** A node, how deep it is from a hub (-1 when no link reaches it), and the node and link it is reached through. */
data class Placed(val node: MeshNode, val depth: Int, val parent: String? = null, val link: MeshLink? = null)

private val RANK = mapOf("strong" to 3, "medium" to 2, "weak" to 1)

/** The nodes as a tree from the hubs, strongest links first, depth first; those no link reaches come last. */
fun meshTree(nodes: List<MeshNode>, links: List<MeshLink>): List<Placed> {
    val byId = nodes.associateBy { it.id }
    val sorted = links.sortedByDescending { RANK[it.strength] ?: 0 }
    val placed = LinkedHashMap<String, Placed>()
    var level = nodes.filter { it.role == "hub" }
    level.forEach { placed[it.id] = Placed(it, 0) }
    var depth = 1
    while (level.isNotEmpty()) {
        val from = level.map { it.id }.toSet()
        val next = mutableListOf<MeshNode>()
        for (link in sorted) {
            for ((parent, child) in listOf(link.source to link.target, link.target to link.source)) {
                val node = byId[child] ?: continue
                if (parent !in from || child in placed) continue
                placed[child] = Placed(node, depth, parent, link)
                next += node
            }
        }
        level = next
        depth++
    }
    val out = mutableListOf<Placed>()
    fun walk(p: Placed) {
        out += p
        placed.values.filter { it.parent == p.node.id }.forEach(::walk)
    }
    placed.values.filter { it.depth == 0 }.forEach(::walk)
    nodes.filter { it.id !in placed }.forEach { out += Placed(it, -1) }
    return out
}

private fun JsonObject.str(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull

fun meshNodes(state: JsonObject): List<MeshNode> = (state["nodes"] as? JsonArray).orEmpty().mapNotNull { it as? JsonObject }.mapNotNull { o ->
    MeshNode(o.str("id") ?: return@mapNotNull null, o.str("ref"), o.str("role") ?: "end", o.str("network"), (o["online"] as? JsonPrimitive)?.booleanOrNull != false)
}

fun meshLinks(state: JsonObject): List<MeshLink> = (state["links"] as? JsonArray).orEmpty().mapNotNull { it as? JsonObject }.mapNotNull { o ->
    MeshLink(o.str("source") ?: return@mapNotNull null, o.str("target") ?: return@mapNotNull null, o.str("strength"))
}

@Composable
private fun strengthText(strength: String?) = stringResource(
    when (strength) {
        "strong" -> Res.string.mesh_signal_strong
        "medium" -> Res.string.mesh_signal_medium
        "weak" -> Res.string.mesh_signal_weak
        else -> Res.string.mesh_signal_unknown
    },
)

/**
 * The network of a gateway (Matter, Z-Wave…): each device under the one it goes through, with the
 * strength of its link; survey again, add a device by its code, test or remove one.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MeshSheet(gateway: DeviceView, ctx: HomeContext, onDismiss: () -> Unit) {
    val state = gateway.state ?: JsonObject(emptyMap())
    val nodes = meshNodes(state)
    val tree = meshTree(nodes, meshLinks(state))
    val scanning = (state["scanning"] as? JsonPrimitive)?.booleanOrNull == true
    val scannedAt = (state["scanned_at"] as? JsonPrimitive)?.longOrNull
    val adding = state.str("adding")
    val zwave = nodes.any { it.role == "hub" && it.network == "zwave" }
    val act = { action: String, params: Map<String, String> ->
        ctx.hub.act(ctx.serverId, gateway, "network.mesh", action, JsonObject(params.mapValues { JsonPrimitive(it.value) }))
    }
    // Surveyed when first opened; after that on demand, as it loads the network.
    LaunchedEffect(gateway.id) { if (scannedAt == null && !scanning) act("scan", emptyMap()) }
    var selected by remember { mutableStateOf<String?>(null) }
    var removing by remember { mutableStateOf<Placed?>(null) }

    val hubName = @Composable { node: MeshNode ->
        stringResource(
            when (node.network) {
                "zigbee" -> Res.string.mesh_coordinator
                "zwave" -> Res.string.mesh_controller_zwave
                "thread" -> Res.string.mesh_border_router
                else -> Res.string.mesh_wifi_access_point
            },
        )
    }
    val other = stringResource(Res.string.mesh_other)
    val named = @Composable { node: MeshNode ->
        val own = node.ref?.let { r -> ctx.devices.filter { d -> d.id != gateway.id && d.referenceText()?.let { it == r || it.startsWith("$r/") } == true } }.orEmpty()
        when {
            own.size > 1 -> "${own[0].name} +${own.size - 1}"
            own.size == 1 -> own[0].name
            node.role == "hub" -> hubName(node)
            else -> other
        }
    }
    val relay = stringResource(Res.string.mesh_relay)
    val unreachable = stringResource(Res.string.mesh_unreachable)
    val kind = { node: MeshNode ->
        listOfNotNull(
            when (node.network) {
                "thread" -> "Thread"
                "wifi" -> "Wi-Fi"
                else -> null
            },
            relay.takeIf { node.role == "router" },
            unreachable.takeIf { !node.online },
        ).joinToString(" · ")
    }

    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(stringResource(Res.string.mesh_title), fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                    Text(
                        when {
                            scanning -> stringResource(Res.string.mesh_scanning)
                            scannedAt != null -> stringResource(Res.string.mesh_scanned, relativeTime(scannedAt))
                            else -> stringResource(Res.string.mesh_not_yet)
                        },
                        fontSize = 13.sp,
                        color = Fz.colors.muted,
                    )
                }
                OutlinedButton(onClick = { act("scan", emptyMap()) }, enabled = !scanning && gateway.usable) {
                    Icon(FzIcons.RefreshCw, null, Modifier.size(16.dp))
                    Text(stringResource(Res.string.mesh_refresh), Modifier.padding(start = 6.dp))
                }
            }
            if (adding != null && gateway.usable) AddByCode(adding, state.str("add_error"), zwave) { code -> act("add", mapOf("code" to code)) }
            tree.forEach { p ->
                val open = selected == p.node.id
                Surface(
                    shape = RoundedCornerShape(16.dp),
                    tonalElevation = if (open) 2.dp else 0.dp,
                    modifier = Modifier.fillMaxWidth().padding(start = (p.depth.coerceAtLeast(0) * 20).dp).clickable { selected = if (open) null else p.node.id },
                ) {
                    Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Column(Modifier.weight(1f)) {
                                Text(named(p.node), fontWeight = FontWeight.Medium)
                                val k = kind(p.node)
                                if (k.isNotEmpty()) Text(k, fontSize = 13.sp, color = if (p.node.online) Fz.colors.muted else MaterialTheme.colorScheme.error)
                            }
                            p.link?.let { Text(strengthText(it.strength), fontSize = 13.sp) }
                        }
                        if (open) {
                            p.parent?.let { parent -> nodes.firstOrNull { it.id == parent }?.let { Text(stringResource(Res.string.mesh_via, named(it)), fontSize = 13.sp, color = Fz.colors.muted) } }
                            val ref = p.node.ref
                            if (adding != null && ref != null && gateway.usable) {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    if (!zwave) OutlinedButton(onClick = { act("ping", mapOf("node" to ref)) }) { Text(stringResource(Res.string.mesh_ping)) }
                                    OutlinedButton(onClick = { removing = p }) { Text(stringResource(if (zwave) Res.string.mesh_remove_zwave else Res.string.mesh_remove)) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    removing?.let { p ->
        ConfirmDialog(
            title = stringResource(if (zwave) Res.string.mesh_remove_confirm_zwave else Res.string.mesh_remove_confirm, named(p.node)),
            confirm = stringResource(if (zwave) Res.string.mesh_remove_zwave else Res.string.mesh_remove),
            text = stringResource(
                when {
                    !zwave -> Res.string.mesh_remove_text
                    p.node.online -> Res.string.mesh_remove_text_zwave
                    else -> Res.string.mesh_remove_text_zwave_offline
                },
            ),
            onConfirm = {
                p.node.ref?.let { act("remove", mapOf("node" to it)) }
                removing = null
                selected = null
            },
            onDismiss = { removing = null },
        )
    }
}

/** Adding a device: a Matter one already on the network with the code its app shares, a Z-Wave one by inclusion. */
@Composable
private fun AddByCode(adding: String, reason: String?, zwave: Boolean, add: (String) -> Unit) {
    var code by remember { mutableStateOf("") }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(stringResource(if (zwave) Res.string.mesh_add_zwave else Res.string.mesh_add_matter), fontWeight = FontWeight.Medium)
        when (adding) {
            "running" -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                CircularProgressIndicator(Modifier.size(18.dp), strokeWidth = 2.dp)
                Text(stringResource(if (zwave) Res.string.mesh_add_running_zwave else Res.string.mesh_add_running), fontSize = 13.sp, modifier = Modifier.weight(1f))
            }
            else -> {
                Text(stringResource(if (zwave) Res.string.mesh_add_hint_zwave else Res.string.mesh_add_hint), fontSize = 13.sp, color = Fz.colors.muted)
                if (adding == "failed") {
                    val why = when {
                        zwave && reason == "PIN" -> Res.string.mesh_add_failed_pin
                        zwave -> Res.string.mesh_add_failed_zwave
                        else -> Res.string.mesh_add_failed
                    }
                    Text(listOfNotNull(stringResource(why), reason?.takeIf { it != "PIN" }).joinToString("\n"), fontSize = 13.sp, color = MaterialTheme.colorScheme.error)
                }
                OutlinedTextField(
                    value = code,
                    onValueChange = { code = it },
                    label = { Text(stringResource(Res.string.mesh_code)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(onClick = { add(code.trim()) }, enabled = zwave || code.isNotBlank()) { Text(stringResource(Res.string.mesh_add)) }
            }
        }
    }
}

private fun DeviceView.referenceText(): String? = (reference as? JsonPrimitive)?.contentOrNull
