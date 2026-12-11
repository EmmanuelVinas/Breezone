package com.breezone.app.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.OutlinedIconButton
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.CatalogField
import com.breezone.app.data.CatalogTrait
import com.breezone.app.data.CatalogWidget
import com.breezone.app.data.DeviceView
import com.breezone.app.data.resolvedBy
import com.breezone.app.data.traitOf
import com.breezone.app.resources.Res
import com.breezone.app.resources.common_minus
import com.breezone.app.resources.common_no
import com.breezone.app.resources.common_plus
import com.breezone.app.resources.common_yes
import com.breezone.app.resources.device_unavailable
import com.breezone.app.resources.remote_channel
import com.breezone.app.resources.remote_open
import com.breezone.app.resources.remote_volume
import com.breezone.app.ui.components.FzSlider
import com.breezone.app.ui.decimalSeparator
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import org.jetbrains.compose.resources.stringResource
import kotlin.math.roundToInt

/** The widgets this version of the app knows; any other shows its field as a value. */
private val KNOWN = setOf("value", "toggle", "slider", "stepper", "gauge", "enum", "button", "color", "remote", "buttons")

/** The colours offered by the « color » widget (no colour picker in Compose Multiplatform). */
private val SWATCHES = listOf("#ffffff", "#ffd8a8", "#ffa94d", "#ff6b6b", "#f06595", "#cc5de8", "#5c7cfa", "#22b8cf", "#51cf66", "#fcc419")

/** "#rrggbb" → its colour. */
private fun hexColor(hex: String): Color? =
    hex.removePrefix("#").takeIf { it.length == 6 }?.toLongOrNull(16)?.let { Color(0xFF000000 or it) }

private data class Piece(val trait: CatalogTrait, val widget: CatalogWidget, val field: CatalogField?)

/** The pieces of a device's card from its traits' descriptors (`ui.card`); pictures and charts left to a detail. */
private fun pieces(d: DeviceView, catalog: List<CatalogTrait>): List<Piece> = d.traits.flatMap { id ->
    val trait = catalog.traitOf(id) ?: return@flatMap emptyList()
    trait.ui?.card.orEmpty().filter { it.widget != "picture" && it.widget != "chart" }.map { w -> Piece(trait, w, trait.state.firstOrNull { it.name == w.field }) }
}

private const val MESH = "network.mesh@1"

/** The pieces of the detail of one trait (`ui.detail`), shown in the remote's sheet. */
private fun detailPieces(trait: CatalogTrait): List<Piece> =
    trait.ui?.detail.orEmpty().filter { it.widget != "picture" && it.widget != "chart" }.map { w -> Piece(trait, w, trait.state.firstOrNull { it.name == w.field }) }

/** A value of a field in words: an enum's label, a number and its unit. */
@Composable
private fun fieldText(field: CatalogField, value: JsonElement?): String? {
    val p = value as? JsonPrimitive ?: return null
    return when (field.type) {
        "bool" -> p.booleanOrNull?.let { stringResource(if (it) Res.string.common_yes else Res.string.common_no) }
        "enum" -> p.contentOrNull?.let { field.valueLabels[it]?.text() ?: it }
        "integer", "number" -> p.doubleOrNull?.let { v ->
            val n = if (field.type == "integer") v.roundToInt().toString() else ((v * 10).roundToInt() / 10.0).toString().replace('.', decimalSeparator())
            listOfNotNull(n, field.unit).joinToString(" ")
        }
        else -> p.contentOrNull
    }
}

/**
 * A device of a kind this version of the app does not know (a module installed from a library may
 * bring one), a speaker or a TV: its name, what sums it up, and its controls as its traits describe them.
 */
@Composable
fun GenericEntry(d: DeviceView, ctx: HomeContext, detail: Boolean = false) {
    val catalog by produceState<List<CatalogTrait>?>(null, ctx.serverId, d.traits) { value = ctx.hub.catalog(ctx.serverId, d.traits) }
    val list = catalog.orEmpty()
    val state = d.state ?: JsonObject(emptyMap())
    val primary = d.traits.firstNotNullOfOrNull { id ->
        val t = list.traitOf(id) ?: return@firstNotNullOfOrNull null
        val field = t.state.firstOrNull { it.name == t.ui?.primary }?.resolvedBy(state) ?: return@firstNotNullOfOrNull null
        fieldText(field, state[field.name])
    }
    val kind = d.deviceKind
    val active = when (kind) {
        DeviceKind.Speaker -> (state["playing"] as? JsonPrimitive)?.booleanOrNull == true
        DeviceKind.Tv -> (state["on"] as? JsonPrimitive)?.booleanOrNull == true
        else -> false
    }
    Column {
        var mesh by remember { mutableStateOf(false) }
        val onClick = if (d.has(MESH)) ({ mesh = true }) else null
        DeviceLine(kind.icon, kind.color(), active, d.name, if (!d.available) stringResource(Res.string.device_unavailable) else primary, onClick = onClick)
        if (mesh) MeshSheet(d, ctx) { mesh = false }
        // The detail leaves out what this device does not have (a fan that does not oscillate).
        val shown = if (detail) d.traits.flatMap { id -> list.traitOf(id)?.let(::detailPieces).orEmpty() }.filter { p -> p.widget.field.let { it == null || it in state } } else pieces(d, list)
        if (shown.isNotEmpty()) {
            Column(Modifier.padding(start = 52.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                shown.forEach { PieceControl(d, it, state, ctx) }
            }
        }
    }
}

/** The keys of a remote (`remote` widget), each sent as the action's parameter. */
@Composable
private fun RemotePad(enabled: Boolean, name: (String) -> String, send: (String) -> Unit) {
    @Composable
    fun key(k: String, icon: ImageVector) = OutlinedIconButton(onClick = { send(k) }, enabled = enabled, modifier = Modifier.size(56.dp), shape = RoundedCornerShape(16.dp)) {
        Icon(icon, name(k), Modifier.size(22.dp))
    }

    @Composable
    fun rocker(up: String, down: String, label: String) = Column(
        Modifier.border(1.dp, Fz.colors.muted.copy(alpha = 0.4f), CircleShape).padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        IconButton(onClick = { send(up) }, enabled = enabled) { Icon(FzIcons.Plus, name(up), Modifier.size(18.dp)) }
        Text(label, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        IconButton(onClick = { send(down) }, enabled = enabled) { Icon(FzIcons.Minus, name(down), Modifier.size(18.dp)) }
    }
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(Fz.colors.card).padding(16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            key("up", FzIcons.ChevronUp)
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                key("left", FzIcons.ChevronLeft)
                FilledIconButton(onClick = { send("ok") }, enabled = enabled, modifier = Modifier.size(56.dp), shape = CircleShape) {
                    Text(name("ok"), fontWeight = FontWeight.SemiBold)
                }
                key("right", FzIcons.ChevronRight)
            }
            key("down", FzIcons.ChevronDown)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            key("back", FzIcons.Undo2)
            key("home", FzIcons.House)
            key("menu", FzIcons.Menu)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            rocker("volume_up", "volume_down", stringResource(Res.string.remote_volume))
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                key("play_pause", FzIcons.Pause)
                key("mute", FzIcons.VolumeX)
                key("info", FzIcons.Info)
            }
            rocker("channel_up", "channel_down", stringResource(Res.string.remote_channel))
        }
    }
}

/** On a card, a remote is a button that opens the trait's detail in a sheet; in the sheet, its keys. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun RemoteControl(d: DeviceView, piece: Piece, state: JsonObject, ctx: HomeContext, inline: Boolean, send: (JsonElement) -> Unit) {
    val (trait, w) = piece
    val param = trait.actions.firstOrNull { it.name == w.action }?.params?.firstOrNull { it.name == w.param }
    val keyName = { k: String -> param?.valueLabels?.get(k)?.text()?.ifEmpty { null } ?: k }
    if (inline) {
        RemotePad(d.usable, keyName) { send(JsonPrimitive(it)) }
        return
    }
    var open by remember { mutableStateOf(false) }
    OutlinedButton(onClick = { open = true }, enabled = d.available) {
        Icon(FzIcons.Gamepad2, null, Modifier.size(16.dp))
        Text(stringResource(Res.string.remote_open), Modifier.padding(start = 6.dp))
    }
    if (open) {
        ModalBottomSheet(onDismissRequest = { open = false }, sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))) {
            Column(
                Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Text(d.name, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                detailPieces(trait).forEach { PieceControl(d, it, state, ctx, inline = true) }
            }
        }
    }
}

/** One button per entry of a list field (the buttons of a remote driven by codes). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ButtonGrid(value: JsonElement?, enabled: Boolean, current: String? = null, word: (String) -> String = { it }, press: (String) -> Unit) {
    val entries = (value as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }.orEmpty()
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        entries.forEach { b ->
            if (b == current) {
                Button(onClick = { press(b) }, enabled = enabled, shape = RoundedCornerShape(12.dp)) { Text(word(b), maxLines = 1) }
            } else {
                OutlinedButton(onClick = { press(b) }, enabled = enabled, shape = RoundedCornerShape(12.dp)) { Text(word(b), maxLines = 1) }
            }
        }
    }
}

@Composable
private fun PieceControl(d: DeviceView, piece: Piece, state: JsonObject, ctx: HomeContext, inline: Boolean = false) {
    val (trait, w) = piece
    val field = piece.field?.resolvedBy(state)
    val value = w.field?.let { state[it] }
    val name = field?.label?.text()?.ifEmpty { null } ?: w.field ?: w.action.orEmpty()
    val enabled = d.usable
    val send: (JsonElement) -> Unit = { v ->
        val params = if (w.param != null) JsonObject(mapOf(w.param to v)) else (w.params ?: JsonObject(emptyMap()))
        val optimistic = if (w.param != null && w.field != null) JsonObject(mapOf(w.field to v)) else null
        ctx.hub.act(ctx.serverId, d, trait.trait, w.action ?: "set", params, optimistic)
    }
    val kind = if (w.widget in KNOWN && w.action != null) w.widget else "value"
    when (kind) {
        "remote" -> RemoteControl(d, piece, state, ctx, inline, send)
        "buttons" -> {
            // The words of the parameter's values, when it has some (an enum); the one in use stands out.
            val param = trait.actions.firstOrNull { it.name == w.action }?.params?.firstOrNull { it.name == w.param }
            val current = w.param?.let { (state[it] as? JsonPrimitive)?.contentOrNull }
            ButtonGrid(value, enabled, current, { k -> param?.valueLabels?.get(k)?.text()?.ifEmpty { null } ?: k }) { b ->
                ctx.hub.act(ctx.serverId, d, trait.trait, w.action ?: "press", JsonObject(mapOf((w.param ?: "button") to JsonPrimitive(b))))
            }
        }
        "toggle" -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(name, fontSize = 13.sp, color = Fz.colors.muted, modifier = Modifier.weight(1f))
            Switch(checked = (value as? JsonPrimitive)?.booleanOrNull == true, enabled = enabled, onCheckedChange = { send(JsonPrimitive(it)) })
        }
        "slider" -> {
            val min = (field?.min ?: 0.0).toFloat()
            val max = (field?.max ?: 100.0).toFloat()
            val current = ((value as? JsonPrimitive)?.doubleOrNull ?: min.toDouble()).toFloat()
            Column {
                Row {
                    Text(name, fontSize = 13.sp, color = Fz.colors.muted, modifier = Modifier.weight(1f))
                    if (field != null) Text(fieldText(field, value).orEmpty(), fontSize = 13.sp)
                }
                FzSlider(
                    value = current,
                    onCommit = { raw ->
                        val step = field?.step?.takeIf { it > 0 }
                        val v = step?.let { (min + ((raw - min) / it).roundToInt() * it).coerceIn(min.toDouble(), max.toDouble()) } ?: raw.toDouble()
                        send(if (field?.type == "integer") JsonPrimitive(v.roundToInt()) else JsonPrimitive(v))
                    },
                    range = min..max,
                    colors = SliderDefaults.colors(),
                    enabled = enabled,
                )
            }
        }
        "stepper" -> {
            val step = field?.step?.takeIf { it > 0 } ?: if (field?.type == "integer") 1.0 else 0.5
            val current = (value as? JsonPrimitive)?.doubleOrNull ?: field?.min ?: 0.0
            val clamp = { v: Double -> v.coerceIn(field?.min ?: Double.NEGATIVE_INFINITY, field?.max ?: Double.POSITIVE_INFINITY) }
            val emit = { v: Double -> send(if (field?.type == "integer") JsonPrimitive(v.roundToInt()) else JsonPrimitive(v)) }
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(name, fontSize = 13.sp, color = Fz.colors.muted, modifier = Modifier.weight(1f))
                IconButton(onClick = { emit(clamp(current - step)) }, enabled = enabled) { Icon(FzIcons.Minus, stringResource(Res.string.common_minus), Modifier.size(18.dp)) }
                Text(field?.let { fieldText(it, value) } ?: current.toString(), fontWeight = FontWeight.Medium)
                IconButton(onClick = { emit(clamp(current + step)) }, enabled = enabled) { Icon(FzIcons.Plus, stringResource(Res.string.common_plus), Modifier.size(18.dp)) }
            }
        }
        "enum" -> Column {
            Text(name, fontSize = 13.sp, color = Fz.colors.muted)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                val current = (value as? JsonPrimitive)?.contentOrNull
                field?.values.orEmpty().forEach { v ->
                    FilterChip(selected = v == current, enabled = enabled, onClick = { send(JsonPrimitive(v)) }, label = { Text(field?.valueLabels?.get(v)?.text() ?: v) })
                }
            }
        }
        "button" -> {
            val shownWhen = w.`when`?.let { (state[it] as? JsonPrimitive)?.booleanOrNull == true } ?: true
            if (shownWhen) {
                val label = trait.actions.firstOrNull { it.name == w.action }?.label?.text()?.ifEmpty { null } ?: w.action.orEmpty()
                OutlinedButton(onClick = { ctx.hub.act(ctx.serverId, d, trait.trait, w.action ?: "set", w.params ?: JsonObject(emptyMap())) }, enabled = enabled) { Text(label) }
            }
        }
        "color" -> Column {
            Text(name, fontSize = 13.sp, color = Fz.colors.muted)
            val current = (value as? JsonPrimitive)?.contentOrNull?.lowercase()
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                SWATCHES.forEach { hex ->
                    val selected = hex == current
                    Box(
                        Modifier.size(28.dp)
                            .clip(CircleShape)
                            .background(hexColor(hex) ?: Fz.colors.muted)
                            .border(if (selected) 3.dp else 1.dp, if (selected) MaterialTheme.colorScheme.primary else Fz.colors.muted, CircleShape)
                            .clickable(enabled = enabled) { send(JsonPrimitive(hex)) }
                            .semantics { contentDescription = hex },
                    )
                }
            }
        }
        else -> {
            val text = field?.let { fieldText(it, value) } ?: return
            Row(Modifier.fillMaxWidth()) {
                Text(name, fontSize = 13.sp, color = Fz.colors.muted, modifier = Modifier.weight(1f))
                Text(text, fontSize = if (w.widget == "gauge") 20.sp else 13.sp, fontWeight = FontWeight.Medium)
            }
        }
    }
}
