package com.breezone.app.ui.home

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.DeviceView
import com.breezone.app.data.Hub
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.UiPage
import com.breezone.app.data.installation
import com.breezone.app.data.modulesHere
import com.breezone.app.resources.Res
import com.breezone.app.resources.module_pad
import com.breezone.app.resources.module_page_gone
import com.breezone.app.resources.module_page_update
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.FzTopBar
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.SectionCard
import com.breezone.app.ui.theme.Fz
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** The blocks this version of the app draws; any other says that it needs an update. */
private val KNOWN_BLOCKS = setOf("devices", "console", "deck", "mixer", "pads", "library")

/** The icon a module's page names (`icons` of `server/contracts/ui.json`). */
fun uiIcon(name: String): ImageVector = when (name) {
    "thermometer" -> FzIcons.Thermometer
    "plug-zap" -> FzIcons.PlugZap
    "lightbulb" -> FzIcons.Lightbulb
    "blinds" -> FzIcons.Blinds
    "app-window" -> FzIcons.AppWindow
    "door-open" -> FzIcons.DoorOpen
    "fan" -> FzIcons.Fan
    "wind" -> FzIcons.Wind
    "power" -> FzIcons.Power
    "solar-panel" -> FzIcons.SolarPanel
    "battery" -> FzIcons.BatteryMedium
    "zap" -> FzIcons.Zap
    "speaker" -> FzIcons.Speaker
    "gamepad" -> FzIcons.Gamepad2
    else -> FzIcons.Box
}

internal fun JsonObject.text(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull

// The spots and the stage show this home's lights and speakers, not those another server shares.
private fun DeviceView.isHere() = source != "breezone.node"

/** A page a module adds to the bar (`pages` of its manifest), drawn from its blocks. */
@Composable
fun ModulePageScreen(serverId: String, installationId: Long?, module: String, pageId: String, nav: HomeNav) {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    val all by hub.devices.collectAsState()
    val deviceStatus by hub.deviceStatus.collectAsState()
    val commandStatus by hub.commandStatus.collectAsState()
    val server = servers.firstOrNull { it.account.id == serverId }
    val inst = installationId?.let { servers.installation(serverId, it) }
    val data = all[serverId] ?: ServerDevices()
    val here = server?.modulesHere(inst) ?: true
    LaunchedEffect(serverId) { hub.followDevices(serverId, withScenes = true) }
    val page = data.pages.firstOrNull { it.module == module && it.id == pageId }
    val ctx = HomeContext(
        hub = hub, serverId = serverId, installation = inst, devices = if (here) data.modules else emptyList(), rooms = data.rooms,
        server = data, pages = AppPage.of(PageContext(inst, data, here)), live = null, day = null, weather = null,
        routines = null, deviceStatus = deviceStatus, commandStatus = commandStatus, nav = nav,
    )
    var focus by remember { mutableStateOf<Int?>(null) }
    val list = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val onLibrary: (Int) -> Unit = { deck ->
        focus = deck
        val at = page?.blocks?.indexOfFirst { it.text("block") == "library" } ?: -1
        if (at >= 0) scope.launch { list.animateScrollToItem(at) }
    }
    // The lights of a page with spots throw their glow on its sides.
    val spots = page?.blocks?.any { it.text("style") == "spots" } == true
    val glowing = if (spots) ctx.devices.filter { it.deviceKind == DeviceKind.Light && it.isHere() } else emptyList()
    Scaffold(topBar = { FzTopBar(page?.label?.text() ?: "") }) { padding ->
        LazyColumn(
            state = list,
            modifier = Modifier.fillMaxSize().spotsGlow(glowing),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (page == null) {
                if (data.loaded) item(key = "gone", contentType = "note") { SectionCard { Muted(stringResource(Res.string.module_page_gone)) } }
            } else {
                itemsIndexed(page.blocks, key = { i, _ -> "block-$i" }, contentType = { _, b -> b.text("block") ?: "" }) { _, b -> PageBlock(b, ctx, page.module, focus, onLibrary) }
            }
        }
    }
}

@Composable
private fun PageBlock(block: JsonObject, ctx: HomeContext, module: String, focus: Int?, onLibrary: (Int) -> Unit) {
    when (block.text("block")?.takeIf { it in KNOWN_BLOCKS }) {
        "devices" -> when (block.text("style")) {
            "stage" -> SpeakerStage(ctx.devices.filter { it.deviceKind.id == block.text("kind") && it.isHere() }, ctx, module)
            "spots" -> LightSpotsRow(ctx.devices.filter { it.deviceKind.id == block.text("kind") && it.isHere() }, ctx)
            else -> DevicesBlock(block, ctx)
        }
        "library" -> MusicLibrary(module, block.words("decks").map { ctx.moduleDevice(module, it) }, ctx, focus)
        "deck", "mixer" -> ctx.moduleDevice(module, block.text("reference"))?.let { d ->
            SectionCard {
                GenericEntry(d, ctx)
                block.text("pads")?.let { ref -> ctx.moduleDevice(module, ref)?.let { PadsGrid(it, ctx) } }
            }
        }
        "pads" -> ctx.moduleDevice(module, block.text("reference"))?.let { SectionCard { PadsGrid(it, ctx) } }
        "console" -> if ((block["parts"] as? JsonArray)?.any { (it as? JsonObject)?.text("block") == "deck" } == true) {
            AmbianceConsole((block["parts"] as JsonArray).mapNotNull { it as? JsonObject }, ctx, module, onLibrary)
        } else Column(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(Fz.colors.card).padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            (block["parts"] as? JsonArray)?.mapNotNull { it as? JsonObject }?.forEach { PageBlock(it, ctx, module, focus, onLibrary) }
        }
        else -> SectionCard { Muted(stringResource(Res.string.module_page_update)) }
    }
}

/** A device of the page's module, by its reference in its source (`deck_a`). */
internal fun HomeContext.moduleDevice(module: String, reference: String?): DeviceView? =
    devices.firstOrNull { it.source == module && (it.reference as? JsonPrimitive)?.contentOrNull == reference }

internal fun JsonObject.words(key: String): List<String> = (this[key] as? JsonArray)?.map { (it as? JsonPrimitive)?.contentOrNull.orEmpty() }.orEmpty()

/** "#rrggbb" → its colour (the colour a pad was given). */
internal fun padColor(hex: String): Color? =
    hex.removePrefix("#").takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }

/** Its pads: buttons the automations listen to, with the names and colours given them. */
@Composable
private fun PadsGrid(d: DeviceView, ctx: HomeContext) {
    val state = d.state ?: JsonObject(emptyMap())
    val count = ((state["buttons"] as? JsonPrimitive)?.contentOrNull?.toIntOrNull() ?: 1).coerceAtLeast(1)
    val labels = state.words("labels")
    val colors = state.words("colors")
    Column(Modifier.fillMaxWidth().padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        (0 until count).chunked(4).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                row.forEach { i ->
                    val color = colors.getOrNull(i)?.let(::padColor)
                    Box(
                        Modifier.weight(1f).height(52.dp).clip(RoundedCornerShape(14.dp))
                            .background(color ?: MaterialTheme.colorScheme.surfaceVariant)
                            .clickable(enabled = d.usable) {
                                ctx.hub.act(ctx.serverId, d, "button", "press", buildJsonObject { put("button", i + 1); put("press", "single") })
                            }
                            .padding(8.dp),
                        contentAlignment = Alignment.BottomStart,
                    ) {
                        Text(
                            labels.getOrNull(i)?.ifEmpty { null } ?: stringResource(Res.string.module_pad, i + 1),
                            fontSize = 11.sp,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 2,
                            color = if (color != null) Color.Black.copy(alpha = 0.8f) else Fz.colors.muted,
                        )
                    }
                }
                repeat(4 - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

/** The devices of a kind: cards side by side on a tablet, with a picture of a speaker. */
@Composable
private fun DevicesBlock(block: JsonObject, ctx: HomeContext) {
    val kind = block.text("kind")
    val shown = ctx.devices.filter { kind == null || it.deviceKind.id == kind }
    val visual = block.text("style") == "visual"
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val columns = if (visual) (maxWidth / 240.dp).toInt().coerceIn(1, 4) else (maxWidth / 360.dp).toInt().coerceIn(1, 2)
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            shown.chunked(columns).forEach { row ->
                Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    row.forEach { d -> Box(Modifier.weight(1f)) { DeviceCard(d, ctx, visual) } }
                    repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
    }
}

@Composable
private fun DeviceCard(d: DeviceView, ctx: HomeContext, visual: Boolean) {
    val playing = (d.state?.get("playing") as? JsonPrimitive)?.booleanOrNull == true
    SectionCard {
        if (visual) {
            Box(
                Modifier.fillMaxWidth().height(104.dp).clip(RoundedCornerShape(16.dp)).background(MaterialTheme.colorScheme.background),
                contentAlignment = Alignment.Center,
            ) {
                if (d.deviceKind == DeviceKind.Speaker) SpeakerPicture(lit = d.available && playing)
                else Icon(d.deviceKind.icon, null, Modifier.size(40.dp), tint = Fz.colors.muted)
            }
            Spacer(Modifier.height(8.dp))
        }
        GenericEntry(d, ctx)
    }
}

/** A speaker drawn flat, lit while it plays. */
@Composable
private fun SpeakerPicture(lit: Boolean) {
    val dots = if (lit) MaterialTheme.colorScheme.primary else Fz.colors.muted.copy(alpha = 0.4f)
    val body = MaterialTheme.colorScheme.surfaceVariant
    val edge = Color.White.copy(alpha = 0.12f)
    Canvas(Modifier.width(56.dp).height(90.dp)) {
        val r = CornerRadius(14.dp.toPx())
        drawRoundRect(body, cornerRadius = r)
        drawRoundRect(edge, cornerRadius = r, style = Stroke(1.dp.toPx()))
        val step = size.width / 7f
        for (i in 0 until 5) for (j in 0 until 8) {
            drawCircle(dots, radius = 1.3.dp.toPx(), center = Offset(step * (1.5f + i), size.height * 0.24f + j * step))
        }
        drawCircle(dots, radius = 2.dp.toPx(), center = Offset(size.width / 2f, size.height * 0.11f))
    }
}

/** The pages of the modules, as entries of the bar after those of the app. */
fun modulePages(data: ServerDevices, here: Boolean): List<UiPage> = if (here) data.pages else emptyList()
