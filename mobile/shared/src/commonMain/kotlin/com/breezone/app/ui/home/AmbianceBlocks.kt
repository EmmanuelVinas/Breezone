package com.breezone.app.ui.home

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.DeviceView
import com.breezone.app.data.MediaFolder
import com.breezone.app.data.LightState
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.LightScenesRow
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.SectionCard
import com.breezone.app.ui.screens.glow
import com.breezone.app.ui.screens.setLight
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.math.roundToInt
import androidx.compose.material3.rememberSliderState

private fun JsonObject.int(key: String) = (this[key] as? JsonPrimitive)?.doubleOrNull?.roundToInt()
private fun JsonObject.flag(key: String) = (this[key] as? JsonPrimitive)?.booleanOrNull == true
private fun JsonObject.words(key: String, nonEmpty: Boolean) = words(key).filter { !nonEmpty || it.isNotEmpty() }
private val DeviceView.st get() = state ?: JsonObject(emptyMap())

@Composable
private fun deckColor(index: Int) = if (index == 0) MaterialTheme.colorScheme.primary else Fz.colors.warning

/** Until a speaker has read the tags of a file, its title is the name of the file. */
private val AUDIO_EXT = Regex("\\.(mp3|m4a|aac|flac|wav|ogg)$", RegexOption.IGNORE_CASE)

private fun clock(seconds: Int): String {
    val s = seconds.coerceAtLeast(0)
    return "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
}

private fun HomeContext.act(d: DeviceView, trait: String, action: String, params: JsonObject = JsonObject(emptyMap()), optimistic: JsonObject? = null) =
    hub.act(serverId, d, trait, action, params, optimistic)

// ---------------------------------------------------------------------------------------------
// Speakers
// ---------------------------------------------------------------------------------------------

private fun isBar(model: String?) = model != null && Regex("beam|arc|ray|playbar|playbase|bar", RegexOption.IGNORE_CASE).containsMatchIn(model)

private val Cabinet = listOf(Color(0xFF3A3F4B), Color(0xFF22262F), Color(0xFF171A21))
private val ConeBrush = { c: Offset, r: Float -> Brush.radialGradient(listOf(Color(0xFF4A4E58), Color(0xFF1E2128), Color(0xFF121419)), center = c - Offset(r * .2f, r * .25f), radius = r * 1.3f) }

private fun DrawScope.driver(c: Offset, r: Float, beat: Float) {
    drawCircle(Color(0xFF0E1015), r, c)
    drawCircle(ConeBrush(c, r * .86f * beat), r * .86f * beat, c)
    drawCircle(Brush.radialGradient(listOf(Color(0xFF8A8E98), Color(0xFF2A2D35), Color(0xFF15171C)), center = c - Offset(r * .1f, r * .12f), radius = r * .4f), r * .32f * beat, c)
}

/** A speaker drawn as one: a cabinet, a tweeter, a woofer that beats while it plays. */
@Composable
fun SpeakerDrawing(model: String?, playing: Boolean, ring: Color?) {
    val beat by rememberInfiniteTransition().animateFloat(1f, if (playing) .94f else 1f, infiniteRepeatable(tween(460), RepeatMode.Reverse))
    val bar = isBar(model)
    Canvas(if (bar) Modifier.width(200.dp).height(64.dp) else Modifier.width(84.dp).height(120.dp)) {
        val w = size.width
        val h = size.height
        if (bar) {
            drawRoundRect(Brush.linearGradient(Cabinet), Offset(0f, h * .1f), Size(w, h * .72f), CornerRadius(h * .36f))
            if (playing && ring != null) drawRoundRect(ring, Offset(-2f, h * .1f - 2f), Size(w + 4f, h * .72f + 4f), CornerRadius(h * .38f), style = Stroke(2.dp.toPx()))
            listOf(.22f, .5f, .78f).forEach { x -> driver(Offset(w * x, h * .46f), h * .22f, beat) }
        } else {
            drawRoundRect(Color(0xFF101217), Offset(w * .82f, h * .04f), Size(w * .16f, h * .94f), CornerRadius(6f))
            drawRoundRect(Brush.linearGradient(Cabinet), Offset.Zero, Size(w * .84f, h), CornerRadius(10.dp.toPx()))
            driver(Offset(w * .42f, h * .22f), w * .15f, 1f)
            val woofer = Offset(w * .42f, h * .62f)
            if (playing && ring != null) drawCircle(ring, w * .34f, woofer, style = Stroke(2.dp.toPx()))
            driver(woofer, w * .3f, beat)
        }
    }
}

@Composable
private fun DeckTag(deck: Int?) {
    val (text, color) = when (deck) {
        0 -> "A" to MaterialTheme.colorScheme.primary
        1 -> "B" to Fz.colors.warning
        else -> stringResource(Res.string.ambiance_free) to Fz.colors.muted
    }
    Text(text, fontSize = 10.sp, fontWeight = FontWeight.Bold, color = color, modifier = Modifier.clip(RoundedCornerShape(6.dp)).background(color.copy(alpha = .16f)).padding(horizontal = 6.dp, vertical = 2.dp))
}

/** Columns of coloured cells and their reflection behind the speakers while one plays (an
 * animation: Sonos does not give the sound itself). */
@Composable
private fun Equalizer(level: Float, modifier: Modifier) {
    val shown by androidx.compose.animation.core.animateFloatAsState(level, tween(1200))
    val t by rememberInfiniteTransition().animateFloat(0f, 100f, infiniteRepeatable(tween(100_000, easing = LinearEasing)))
    Canvas(modifier) {
        if (shown < .01f) return@Canvas
        val columns = 24
        val cw = size.width / columns
        val base = size.height * .74f
        val cell = size.height * .04f
        for (i in 0 until columns) {
            val wave = .25f + .6f * kotlin.math.abs(kotlin.math.sin(t * 1.7f + i * .55f) * kotlin.math.cos(t * .9f + i * .23f))
            val cells = (wave * shown * 12).roundToInt()
            val hue = (280f - i * (300f / columns) + 360f) % 360f
            for (k in 0 until cells) drawRect(Color.hsl(hue, .85f, (.55f + k * .012f).coerceAtMost(.8f), .5f * shown), Offset(i * cw + cw * .12f, base - (k + 1) * (cell + 2f)), Size(cw * .76f, cell))
            for (k in 0 until minOf(cells, 5)) drawRect(Color.hsl(hue, .85f, .55f, (.14f - k * .025f) * shown), Offset(i * cw + cw * .12f, base + 4f + k * (cell + 2f)), Size(cw * .76f, cell))
        }
    }
}

/** The speakers of the home on a stage, each with the deck that plays on it. */
@Composable
fun SpeakerStage(speakers: List<DeviceView>, ctx: HomeContext, module: String) {
    val zones = listOf("deck_a", "deck_b").map { ctx.moduleDevice(module, it)?.st?.words("zone_speakers").orEmpty() }
    val level = speakers.filter { it.available && it.st.flag("playing") }.maxOfOrNull { .45f + .55f * ((it.st.int("volume") ?: 50) / 100f) } ?: 0f
    Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp))) {
    Equalizer(level, Modifier.matchParentSize())
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.Bottom,
    ) {
        speakers.forEach { d ->
            val s = d.st
            val deck = zones.indexOfFirst { d.name in it }.takeIf { it >= 0 }
            val color = deck?.let { deckColor(it) }
            Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                SpeakerDrawing(s.text("model"), d.available && s.flag("playing"), color)
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(d.name, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    DeckTag(deck)
                }
                Box(Modifier.width(88.dp).height(4.dp).clip(CircleShape).background(MaterialTheme.colorScheme.surfaceVariant)) {
                    Box(Modifier.fillMaxWidth((s.int("volume") ?: 0) / 100f).fillMaxHeight().background(color ?: Fz.colors.muted))
                }
            }
        }
    }
    }
}

// ---------------------------------------------------------------------------------------------
// Lights
// ---------------------------------------------------------------------------------------------

private fun DeviceView.lightColor(): Color? {
    val s = stateAs(LightState.serializer()) ?: return null
    return if (available && s.on) s.glow(Color(0xFFFFD59A)) else null
}

/** The glow of the lights on the sides of the page, as the spots of the web throw it. */
fun Modifier.spotsGlow(lights: List<DeviceView>): Modifier = drawBehind {
    lights.forEachIndexed { i, d ->
        val color = d.lightColor() ?: return@forEachIndexed
        val strength = ((d.st.int("brightness") ?: 100) / 100f) * .38f
        val left = i % 2 == 0
        val c = Offset(if (left) -size.width * .05f else size.width * 1.05f, size.height * (.12f + (i / 2) * .3f))
        drawCircle(Brush.radialGradient(listOf(color.copy(alpha = strength), Color.Transparent), center = c, radius = size.width * .7f), size.width * .7f, c)
    }
}

/** The lights as small spots: a tap switches one, a drag up or down sets its brightness. */
@Composable
fun LightSpotsRow(lights: List<DeviceView>, ctx: HomeContext) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            lights.forEach { d ->
                val lit = d.lightColor()
                var draft by remember(d.id) { mutableStateOf<Int?>(null) }
                val brightness = draft ?: d.st.int("brightness") ?: 100
                Column(
                    Modifier.width(92.dp).clip(RoundedCornerShape(16.dp))
                        .background(Brush.radialGradient(listOf((lit ?: Color.Transparent).copy(alpha = if (lit != null) brightness / 260f else 0f), Color.Transparent)))
                        // Keyed on its state: a tap sends the opposite of what the light is now, not of what it was.
                        .pointerInput(d.id, lit != null, d.usable) { detectTapGestures { if (d.usable) ctx.hub.setLight(ctx.serverId, d, buildJsonObject { put("on", lit == null) }) } }
                        .pointerInput(d.id, brightness) {
                            var v = brightness.toFloat()
                            detectVerticalDragGestures(
                                onDragEnd = { draft?.let { b -> ctx.hub.setLight(ctx.serverId, d, buildJsonObject { put("brightness", b) }) }; draft = null },
                            ) { _, dy -> v = (v - dy / 4f).coerceIn(1f, 100f); draft = v.roundToInt() }
                        }
                        .padding(8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Canvas(Modifier.size(40.dp, 30.dp)) {
                        drawRoundRect(Color(0xFF2A2E38), Offset(size.width * .15f, size.height * .12f), Size(size.width * .7f, size.height * .76f), CornerRadius(8f))
                        drawOval(lit ?: Color(0xFF3A3F4B), Offset(size.width * .78f, size.height * .1f), Size(size.width * .14f, size.height * .8f))
                    }
                    Text(d.name, fontSize = 11.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(if (lit != null) "$brightness %" else stringResource(Res.string.ambiance_off), fontSize = 10.sp, color = Fz.colors.muted)
                }
            }
        }
        LightScenesRow(ctx.serverId, ctx.server)
    }
}

// ---------------------------------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------------------------------

/** A rotary knob: drag up or down, the value is sent when let go. */
@Composable
private fun Knob(label: String, value: Int, min: Int, max: Int, color: Color, enabled: Boolean, unit: String = "", signed: Boolean = false, onCommit: (Int) -> Unit) {
    var draft by remember(value) { mutableStateOf<Int?>(null) }
    val v = draft ?: value
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(label.uppercase(), fontSize = 9.sp, color = Fz.colors.muted, letterSpacing = 1.sp)
        Canvas(
            Modifier.size(42.dp).pointerInput(enabled, value) {
                if (!enabled) return@pointerInput
                var f = value.toFloat()
                detectVerticalDragGestures(onDragEnd = { draft?.let { if (it != value) onCommit(it) }; draft = null }) { _, dy ->
                    f = (f - dy / 120f * (max - min)).coerceIn(min.toFloat(), max.toFloat()); draft = f.roundToInt()
                }
            },
        ) {
            drawCircle(Brush.radialGradient(listOf(Color(0xFF3D4250), Color(0xFF22252D)), center = center - Offset(4f, 5f)))
            drawCircle(Color.White.copy(alpha = .12f), style = Stroke(2.dp.toPx()))
            rotate(((v - min).toFloat() / (max - min)) * 270f - 135f) {
                drawRoundRect(color, Offset(center.x - 2.dp.toPx(), 4.dp.toPx()), Size(4.dp.toPx(), 11.dp.toPx()), CornerRadius(4f))
            }
        }
        Text("${if (signed && v > 0) "+" else ""}$v$unit", fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
    }
}

/** A vertical fader, with the bars of the volume it sets. */
@Composable
private fun Fader(value: Int, color: Color, enabled: Boolean, height: Dp, onCommit: (Int) -> Unit) {
    var draft by remember(value) { mutableStateOf<Int?>(null) }
    val v = draft ?: value
    Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Column(Modifier.height(height), verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.Bottom)) {
                val lit = (v / 100f * 14).roundToInt()
                (13 downTo 0).forEach { k -> Box(Modifier.size(7.dp, 8.dp).clip(RoundedCornerShape(2.dp)).background(if (k < lit) (if (k > 11) Fz.colors.warning else color) else MaterialTheme.colorScheme.surfaceVariant)) }
            }
            BoxWithConstraints(
                Modifier.width(40.dp).height(height).pointerInput(enabled, value) {
                    if (!enabled) return@pointerInput
                    detectVerticalDragGestures(onDragEnd = { draft?.let { if (it != value) onCommit(it) }; draft = null }) { change, _ ->
                        draft = ((1f - change.position.y / size.height) * 100).roundToInt().coerceIn(0, 100)
                    }
                },
            ) {
                Box(Modifier.align(Alignment.Center).width(6.dp).fillMaxHeight().clip(CircleShape).background(MaterialTheme.colorScheme.surfaceVariant))
                val travel = maxHeight - 24.dp
                Box(
                    Modifier.offset(y = travel * (1f - v / 100f)).width(40.dp).height(24.dp).clip(RoundedCornerShape(6.dp))
                        .background(Brush.verticalGradient(listOf(Color(0xFFF2F4F8), Color(0xFFC9CDD6)))),
                    contentAlignment = Alignment.Center,
                ) { Box(Modifier.fillMaxWidth(.8f).height(2.dp).background(color)) }
            }
        }
        Text("$v %", fontSize = 11.sp, color = Fz.colors.muted)
    }
}

/** The wheel of a deck: it turns while it plays; turned by hand it moves within the track (a turn is
 * 20 s), and the speakers go there once it is let go. */
@Composable
private fun Jog(letter: String, color: Color, playing: Boolean, position: Int?, duration: Int?, size: Dp, onSeek: (Int) -> Unit) {
    val spin by rememberInfiniteTransition().animateFloat(0f, 360f, infiniteRepeatable(tween(1800, easing = LinearEasing)))
    var turned by remember { mutableFloatStateOf(0f) }
    var shift by remember { mutableStateOf<Float?>(null) }
    val base = if (playing && shift == null) spin else 0f
    Box(contentAlignment = Alignment.TopCenter) {
        Canvas(
            Modifier.size(size).pointerInput(position, duration) {
                var last = 0f
                var total = 0f
                fun angle(p: Offset) = (atan2(p.y - this.size.height / 2f, p.x - this.size.width / 2f) * 180f / PI.toFloat())
                detectDragGestures(
                    onDragStart = { p -> last = angle(p); total = 0f; shift = 0f },
                    onDragEnd = {
                        val to = if (position != null && duration != null) (position + total / 360f * 20f).roundToInt().coerceIn(0, duration) else null
                        shift = null
                        if (to != null && kotlin.math.abs(total) >= 18f) onSeek(to)
                    },
                    onDragCancel = { shift = null },
                ) { change, _ ->
                    val a = angle(change.position)
                    var da = a - last
                    if (da > 180f) da -= 360f
                    if (da < -180f) da += 360f
                    last = a
                    total += da
                    turned += da
                    shift = total / 360f * 20f
                }
            },
        ) {
            val r = this.size.minDimension / 2f
            drawCircle(Color(0xFF0E1015), r)
            drawCircle(Brush.radialGradient(listOf(Color(0xFF2A2E38), Color(0xFF16181E))), r * .96f)
            rotate(turned + base) {
                for (k in 0 until 60) rotate(k * 6f) { drawLine(Color.White.copy(alpha = .14f), Offset(center.x, center.y - r * .94f), Offset(center.x, center.y - r * .62f), 1.5f) }
                for (k in 1..10) drawCircle(Color.White.copy(alpha = .035f), r * (.38f + k * .022f), style = Stroke(1f))
                drawCircle(color, r * .24f)
                drawRoundRect(Color(0xFFF2F4F8), Offset(center.x - 2.dp.toPx(), center.y - r * .9f), Size(4.dp.toPx(), r * .24f), CornerRadius(4f))
            }
            if (playing) drawArc(color, -120f, 60f, false, Offset(-6f, -6f), Size(this.size.width + 12f, this.size.height + 12f), style = Stroke(3.dp.toPx()))
        }
        Text(letter, Modifier.align(Alignment.Center), fontWeight = FontWeight.ExtraBold, fontSize = 18.sp, color = MaterialTheme.colorScheme.onPrimary)
        shift?.let { s ->
            val label = if (position != null && duration != null) stringResource(Res.string.ambiance_seek, (if (s >= 0) "+" else "−") + kotlin.math.abs(s.roundToInt()), clock((position + s).roundToInt().coerceIn(0, duration))) else "—"
            Text(label, fontSize = 12.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.background, modifier = Modifier.clip(RoundedCornerShape(8.dp)).background(MaterialTheme.colorScheme.onBackground).padding(horizontal = 8.dp, vertical = 3.dp))
        }
    }
}

/** The pads of a deck: buttons the automations listen to. */
@Composable
private fun DeckPads(d: DeviceView?, ctx: HomeContext) {
    if (d == null) return
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        val labels = d.st.words("labels")
        val colors = d.st.words("colors")
        (0 until (d.st.int("buttons") ?: 8)).chunked(4).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                row.forEach { i ->
                    val color = colors.getOrNull(i)?.let(::padColor)
                    Box(
                        Modifier.weight(1f).height(46.dp).clip(RoundedCornerShape(12.dp))
                            .background(color ?: MaterialTheme.colorScheme.surfaceVariant)
                            .clickable(enabled = d.usable) { ctx.act(d, "button", "press", buildJsonObject { put("button", i + 1); put("press", "single") }) }
                            .padding(6.dp),
                        contentAlignment = Alignment.BottomStart,
                    ) {
                        Text(labels.getOrNull(i)?.ifEmpty { null } ?: stringResource(Res.string.module_pad, i + 1), fontSize = 10.sp, fontWeight = FontWeight.Bold, maxLines = 2, color = if (color != null) Color.Black.copy(alpha = .8f) else Fz.colors.muted)
                    }
                }
            }
        }
    }
}

/** Where a deck is in its track, moving on between two readings while it plays. */
@Composable
private fun position(read: Int?, playing: Boolean): Int? {
    var ticks by remember(read) { mutableIntStateOf(0) }
    LaunchedEffect(read, playing) {
        while (playing) {
            delay(1000)
            ticks++
        }
    }
    return read?.plus(ticks)
}

@Composable
private fun SideChip(text: String, on: Boolean, color: Color, onClick: () -> Unit) {
    Text(
        text, fontSize = 10.sp, fontWeight = FontWeight.SemiBold, color = if (on) color else MaterialTheme.colorScheme.onSurface,
        modifier = Modifier.clip(RoundedCornerShape(10.dp)).border(BorderStroke(1.dp, if (on) color else Color.White.copy(alpha = .14f)), RoundedCornerShape(10.dp)).clickable(onClick = onClick).padding(horizontal = 10.dp, vertical = 7.dp),
    )
}

/** A deck: what it plays, its wheel, its transport, its sound or its speakers, its pads. */
@Composable
private fun Deck(d: DeviceView, pads: DeviceView?, index: Int, ctx: HomeContext, speakers: List<String>, onLibrary: () -> Unit) {
    val s = d.st
    val color = deckColor(index)
    val playing = s.flag("playing")
    val duration = s.int("track_duration")
    val at = position(s.int("track_position"), playing && d.available)
    val zone = s.words("zone_speakers", true)
    val usable = d.usable
    var panel by remember { mutableStateOf("sound") }
    Column(Modifier.clip(RoundedCornerShape(22.dp)).background(Fz.colors.card).padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Text(s.text("title")?.ifEmpty { null } ?: s.text("station") ?: stringResource(if (zone.isEmpty()) Res.string.ambiance_no_speaker else Res.string.ambiance_nothing), fontSize = 17.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(listOfNotNull(s.text("artist"), s.text("station").takeIf { s.text("title") != null }).joinToString(" · "), fontSize = 12.sp, color = Fz.colors.muted, maxLines = 1)
            }
            if (zone.isNotEmpty()) Text(zone.joinToString(" + "), fontSize = 11.sp, color = Fz.colors.muted, modifier = Modifier.clip(RoundedCornerShape(6.dp)).background(MaterialTheme.colorScheme.surfaceVariant).padding(horizontal = 6.dp, vertical = 2.dp))
        }
        if (at != null && duration != null) {
            Row { Text(clock(at), fontSize = 11.sp, color = Fz.colors.muted); Spacer(Modifier.weight(1f)); Text("−" + clock(duration - at), fontSize = 11.sp, color = Fz.colors.muted) }
            BoxWithConstraints(
                Modifier.fillMaxWidth().height(24.dp).clip(RoundedCornerShape(8.dp)).background(MaterialTheme.colorScheme.surfaceVariant)
                    .pointerInput(duration, usable) { detectTapGestures { p -> if (usable) ctx.act(d, "audio.deck", "seek", buildJsonObject { put("position", (p.x / size.width * duration).roundToInt()) }) } },
            ) {
                val f = (at.toFloat() / duration).coerceIn(0f, 1f)
                Box(Modifier.fillMaxWidth(f).fillMaxHeight().background(color.copy(alpha = .3f)))
                Box(Modifier.offset(x = maxWidth * f).width(2.dp).fillMaxHeight().background(MaterialTheme.colorScheme.onBackground))
            }
        }
        BoxWithConstraints(Modifier.fillMaxWidth()) {
            val jog = (maxWidth * .46f).coerceIn(120.dp, 220.dp)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Jog(if (index == 0) "A" else "B", color, playing && d.available, at, duration, jog) { ctx.act(d, "audio.deck", "seek", buildJsonObject { put("position", it) }) }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Icon(FzIcons.ChevronLeft, stringResource(Res.string.ambiance_previous), Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).border(1.dp, Color.White.copy(alpha = .14f), RoundedCornerShape(12.dp)).clickable(enabled = usable) { ctx.act(d, "audio.deck", "previous") }.padding(10.dp))
                        Box(
                            Modifier.size(54.dp).clip(RoundedCornerShape(16.dp)).background(color).clickable(enabled = usable && zone.isNotEmpty()) {
                                ctx.act(d, "audio.deck", "set", buildJsonObject { put("playing", !playing) }, buildJsonObject { put("playing", !playing) })
                            },
                            contentAlignment = Alignment.Center,
                        ) {
                            if (playing) Row(horizontalArrangement = Arrangement.spacedBy(5.dp)) { repeat(2) { Box(Modifier.size(5.dp, 18.dp).background(MaterialTheme.colorScheme.onPrimary)) } }
                            else Icon(FzIcons.Play, stringResource(Res.string.ambiance_play), tint = MaterialTheme.colorScheme.onPrimary)
                        }
                        Icon(FzIcons.ChevronRight, stringResource(Res.string.ambiance_next), Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).border(1.dp, Color.White.copy(alpha = .14f), RoundedCornerShape(12.dp)).clickable(enabled = usable) { ctx.act(d, "audio.deck", "next") }.padding(10.dp))
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        SideChip(stringResource(Res.string.ambiance_sound), panel == "sound", color) { panel = "sound" }
                        SideChip(stringResource(Res.string.ambiance_music), false, color, onLibrary)
                        SideChip(stringResource(Res.string.ambiance_speakers), panel == "speakers", color) { panel = "speakers" }
                        SideChip(stringResource(Res.string.ambiance_playlist), panel == "queue", color) { panel = "queue" }
                    }
                    if (panel == "sound") {
                        val ok = usable && zone.isNotEmpty()
                        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.Bottom) {
                            Knob(stringResource(Res.string.ambiance_bass), s.int("bass") ?: 0, -10, 10, color, ok, signed = true) { ctx.act(d, "audio.deck", "tone", buildJsonObject { put("bass", it) }) }
                            Knob(stringResource(Res.string.ambiance_treble), s.int("treble") ?: 0, -10, 10, color, ok, signed = true) { ctx.act(d, "audio.deck", "tone", buildJsonObject { put("treble", it) }) }
                            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                                Text(stringResource(Res.string.ambiance_loudness).uppercase(), fontSize = 9.sp, color = Fz.colors.muted)
                                Switch(s.flag("loudness"), { v -> ctx.act(d, "audio.deck", "tone", buildJsonObject { put("loudness", v) }) }, enabled = ok)
                            }
                        }
                    } else if (panel == "speakers") {
                        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            speakers.forEach { name ->
                                val mine = name in zone
                                Text(
                                    name, fontSize = 12.sp, fontWeight = if (mine) FontWeight.SemiBold else FontWeight.Normal, color = if (mine) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                                    modifier = Modifier.clip(CircleShape).background(if (mine) color else Color.Transparent).border(1.dp, if (mine) Color.Transparent else Color.White.copy(alpha = .14f), CircleShape)
                                        .clickable(enabled = usable) { ctx.act(d, "audio.deck", "toggle_speaker", buildJsonObject { put("speaker", name) }) }.padding(horizontal = 10.dp, vertical = 5.dp),
                                )
                            }
                        }
                    }
                }
            }
        }
        if (panel == "queue") QueueList(s.words("queue"), s.int("track"), playing, color, usable) { n -> ctx.act(d, "audio.deck", "play_track", buildJsonObject { put("track", n) }) }
        DeckPads(pads, ctx)
    }
}

/** The queue of a deck: a tap plays a track. */
@Composable
private fun QueueList(queue: List<String>, track: Int?, playing: Boolean, color: Color, enabled: Boolean, onPlay: (Int) -> Unit) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(MaterialTheme.colorScheme.background.copy(alpha = .6f)).padding(8.dp)) {
        if (queue.isEmpty()) {
            Muted(stringResource(Res.string.ambiance_queue_empty))
        } else {
            queue.take(60).forEachIndexed { i, title ->
                val current = track == i + 1
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable(enabled = enabled) { onPlay(i + 1) }.padding(horizontal = 6.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(if (current && playing) "▶" else "${i + 1}", fontSize = 12.sp, color = if (current) color else Fz.colors.muted, modifier = Modifier.width(22.dp))
                    Text(title.replace(AUDIO_EXT, "").ifEmpty { stringResource(Res.string.ambiance_untitled) }, fontSize = 13.sp, fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal, color = if (current) color else MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

/** The table: the volume of each deck, the main volume, the fade, the crossfader. */
@Composable
private fun Mixer(table: DeviceView, decks: List<DeviceView?>, ctx: HomeContext, compact: Boolean) {
    val s = table.st
    val usable = table.usable
    val primary = MaterialTheme.colorScheme.primary
    val set = { p: JsonObject -> ctx.act(table, "audio.mixer", "set", p, p) }
    Column(Modifier.clip(RoundedCornerShape(22.dp)).background(Fz.colors.card).padding(12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(Res.string.ambiance_table), fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            OutlinedButton(onClick = { decks.filterNotNull().forEach { ctx.act(it, "audio.deck", "set", buildJsonObject { put("playing", false) }) } }, enabled = usable) {
                Text(stringResource(Res.string.ambiance_stop_all), fontSize = 11.sp)
            }
        }
        if (!compact) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceAround, verticalAlignment = Alignment.CenterVertically) {
                decks.getOrNull(0)?.let { d -> Fader(d.st.int("volume") ?: 0, primary, d.usable, 170.dp) { v -> ctx.act(d, "audio.deck", "set", buildJsonObject { put("volume", v) }, buildJsonObject { put("volume", v) }) } }
                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Knob(stringResource(Res.string.ambiance_main), s.int("master") ?: 100, 0, 100, primary, usable, unit = " %") { set(buildJsonObject { put("master", it) }) }
                    Knob(stringResource(Res.string.ambiance_fade), s.int("fade_s") ?: 8, 0, 30, primary, usable, unit = " s") { set(buildJsonObject { put("fade_s", it) }) }
                }
                decks.getOrNull(1)?.let { d -> Fader(d.st.int("volume") ?: 0, Fz.colors.warning, d.usable, 170.dp) { v -> ctx.act(d, "audio.deck", "set", buildJsonObject { put("volume", v) }, buildJsonObject { put("volume", v) }) } }
            }
        }
        Crossfader(s.int("crossfader") ?: 50, usable) { set(buildJsonObject { put("crossfader", it) }) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)) {
            OutlinedButton(onClick = { ctx.act(table, "audio.mixer", "fade", buildJsonObject { put("crossfader", 0) }) }, enabled = usable) { Text(stringResource(Res.string.ambiance_fade_a), fontSize = 11.sp) }
            OutlinedButton(onClick = { ctx.act(table, "audio.mixer", "fade", buildJsonObject { put("crossfader", 100) }) }, enabled = usable) { Text(stringResource(Res.string.ambiance_fade_b), fontSize = 11.sp) }
        }
    }
}

@Composable
private fun Crossfader(value: Int, enabled: Boolean, onCommit: (Int) -> Unit) {
    val state = rememberSliderState(value.toFloat(), trackRange = 0f..100f)
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(value) { if (!dragging) state.value = value.toFloat() }
    Column {
        Slider(
            state = state, enabled = enabled,
            onValueChange = { dragging = true; state.value = it },
            onValueChangeFinished = {
                dragging = false
                state.value.roundToInt().let { if (it != value) onCommit(it) }
                state.value = value.toFloat()
            },
            colors = SliderDefaults.colors(thumbColor = Color(0xFFF2F4F8), activeTrackColor = MaterialTheme.colorScheme.primary.copy(alpha = .6f), inactiveTrackColor = Fz.colors.warning.copy(alpha = .6f)),
        )
        Row {
            Text("A", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.primary)
            Spacer(Modifier.weight(1f))
            Text(stringResource(Res.string.ambiance_crossfader), fontSize = 11.sp, color = Fz.colors.muted)
            Spacer(Modifier.weight(1f))
            Text("B", fontSize = 11.sp, fontWeight = FontWeight.Bold, color = Fz.colors.warning)
        }
    }
}

/** The console of the table: side by side on a tablet, one deck at a time on a phone (the crossfader always shown). */
@Composable
fun AmbianceConsole(parts: List<JsonObject>, ctx: HomeContext, module: String, onLibrary: (Int) -> Unit) {
    val deckParts = parts.filter { it.text("block") == "deck" }
    val decks = deckParts.map { ctx.moduleDevice(module, it.text("reference")) }
    val pads = deckParts.map { ctx.moduleDevice(module, it.text("pads")) }
    val table = parts.firstOrNull { it.text("block") == "mixer" }?.let { ctx.moduleDevice(module, it.text("reference")) }
    val speakers = decks.firstNotNullOfOrNull { it?.st?.words("speakers", true) }.orEmpty()
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth >= 900.dp) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
                decks.getOrNull(0)?.let { Box(Modifier.weight(1f)) { Deck(it, pads.getOrNull(0), 0, ctx, speakers) { onLibrary(0) } } }
                table?.let { Box(Modifier.widthIn(max = 260.dp)) { Mixer(it, decks, ctx, compact = false) } }
                decks.getOrNull(1)?.let { Box(Modifier.weight(1f)) { Deck(it, pads.getOrNull(1), 1, ctx, speakers) { onLibrary(1) } } }
            }
        } else {
            var tab by remember { mutableIntStateOf(0) }
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(stringResource(Res.string.ambiance_deck, "A"), stringResource(Res.string.ambiance_deck, "B"), stringResource(Res.string.ambiance_table)).forEachIndexed { i, label ->
                        SideChip(label, tab == i, if (i == 1) Fz.colors.warning else MaterialTheme.colorScheme.primary) { tab = i }
                    }
                }
                when (tab) {
                    0, 1 -> decks.getOrNull(tab)?.let { Deck(it, pads.getOrNull(tab), tab, ctx, speakers) { onLibrary(tab) } }
                    else -> table?.let { Mixer(it, decks, ctx, compact = false) }
                }
                if (tab != 2) table?.let { Mixer(it, decks, ctx, compact = true) }
            }
        }
    }
}

@Composable
private fun DeckButtons(decks: List<DeviceView?>, hasSpeaker: List<Boolean>, focus: Int?, enabled: Boolean = true, onLoad: (DeviceView) -> Unit) {
    decks.forEachIndexed { i, d ->
        if (d != null) {
            val c = deckColor(i)
            val on = enabled && hasSpeaker[i] && d.usable
            Text(
                if (i == 0) "A" else "B", fontSize = 12.sp, fontWeight = FontWeight.Bold, color = if (on) c else Fz.colors.muted,
                modifier = Modifier.clip(RoundedCornerShape(9.dp)).border(if (focus == i) 2.dp else 1.dp, if (focus == i) c else Color.White.copy(alpha = .14f), RoundedCornerShape(9.dp))
                    .clickable(enabled = on) { onLoad(d) }.padding(horizontal = 12.dp, vertical = 6.dp),
            )
        }
    }
}

/** The albums of the folder the module offers, read only: its folders, then its songs (one played with those after it). */
@Composable
private fun FolderBrowser(root: MediaFolder, module: String, decks: List<DeviceView?>, hasSpeaker: List<Boolean>, ctx: HomeContext, focus: Int?) {
    var path by remember { mutableStateOf("") }
    var folder by remember { mutableStateOf<MediaFolder?>(root) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(path) {
        if (path.isEmpty()) {
            folder = root
            return@LaunchedEffect
        }
        folder = null
        error = null
        try {
            folder = ctx.hub.api(ctx.serverId)?.mediaFolder(module, path)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message.orEmpty()
        }
    }
    val crumbs = if (path.isEmpty()) emptyList() else path.split('/')
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
        (listOf(stringResource(Res.string.ambiance_albums)) + crumbs).forEachIndexed { i, c ->
            if (i > 0) Icon(FzIcons.ChevronRight, null, Modifier.size(14.dp), tint = Fz.colors.muted)
            val last = i == crumbs.size
            Text(
                c, fontSize = 13.sp, fontWeight = if (last) FontWeight.SemiBold else FontWeight.Normal, color = if (last) MaterialTheme.colorScheme.onSurface else Fz.colors.muted,
                modifier = Modifier.clip(RoundedCornerShape(6.dp)).clickable(enabled = !last) { path = crumbs.take(i).joinToString("/") }.padding(horizontal = 4.dp, vertical = 4.dp),
            )
        }
    }
    val f = folder
    when {
        error != null -> Muted(error.orEmpty())
        f == null -> Unit
        f.problem != null -> Muted(f.problem)
        f.folders.isEmpty() && f.tracks.isEmpty() -> Muted(stringResource(Res.string.ambiance_folder_empty))
        else -> {
            val songs = f.tracks.filter { it.url != null }
            if (songs.isNotEmpty()) {
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(pluralStringResource(Res.plurals.ambiance_tracks, f.tracks.size, f.tracks.size), fontSize = 12.sp, color = Fz.colors.muted, modifier = Modifier.weight(1f))
                    Text(stringResource(Res.string.ambiance_play_all), fontSize = 12.sp, color = Fz.colors.muted)
                    DeckButtons(decks, hasSpeaker, focus) { ctx.hub.playSongs(ctx.serverId, it, songs) }
                }
            }
            f.folders.forEach { name ->
                Row(
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(8.dp)).clickable { path = if (path.isEmpty()) name else "$path/$name" }.padding(vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(FzIcons.Folder, null, Modifier.size(16.dp), tint = Fz.colors.muted)
                    Text(name, fontSize = 14.sp, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Icon(FzIcons.ChevronRight, null, Modifier.size(16.dp), tint = Fz.colors.muted)
                }
            }
            f.tracks.forEach { t ->
                val from = songs.indexOf(t)
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(FzIcons.Music, null, Modifier.size(16.dp), tint = Fz.colors.muted)
                    Text(t.title, fontSize = 14.sp, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    DeckButtons(decks, hasSpeaker, focus, enabled = from >= 0) { ctx.hub.playSongs(ctx.serverId, it, songs.drop(from)) }
                }
            }
            if (f.truncated) Muted(stringResource(Res.string.ambiance_folder_truncated))
        }
    }
}

/** The music to load on the decks: the albums of the folder the module offers, and the favourites of their speakers. */
@Composable
fun MusicLibrary(module: String, decks: List<DeviceView?>, ctx: HomeContext, focus: Int?) {
    val favorites = decks.flatMap { it?.st?.words("favorites", true).orEmpty() }.distinct()
    val hasSpeaker = decks.map { (it?.st?.words("zone_speakers", true) ?: emptyList()).isNotEmpty() }
    var root by remember(module) { mutableStateOf<MediaFolder?>(null) }
    LaunchedEffect(module, ctx.serverId) {
        root = try {
            ctx.hub.api(ctx.serverId)?.mediaFolder(module, "")
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // An older server, or none set: the favourites only.
            null
        }
    }
    val hasFolder = root?.configured == true
    var chosen by remember { mutableStateOf<Boolean?>(null) }
    val showFolder = chosen ?: hasFolder
    SectionCard {
        Text(stringResource(Res.string.ambiance_library), fontWeight = FontWeight.SemiBold)
        if (hasFolder) {
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                SideChip(stringResource(Res.string.ambiance_albums), showFolder, MaterialTheme.colorScheme.primary) { chosen = true }
                SideChip(stringResource(Res.string.ambiance_favorites), !showFolder, MaterialTheme.colorScheme.primary) { chosen = false }
            }
        } else {
            Text(stringResource(Res.string.ambiance_favorites), fontSize = 12.sp, color = Fz.colors.muted)
        }
        Spacer(Modifier.height(6.dp))
        val r = root
        when {
            hasFolder && showFolder && r?.problem != null -> Muted(r.problem)
            hasSpeaker.none { it } -> Muted(stringResource(if (hasFolder && showFolder) Res.string.ambiance_library_empty_albums else Res.string.ambiance_library_empty))
            hasFolder && showFolder && r != null -> FolderBrowser(r, module, decks, hasSpeaker, ctx, focus)
            favorites.isEmpty() -> Muted(stringResource(Res.string.ambiance_no_favorite))
            else -> favorites.forEach { f ->
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(f, fontSize = 14.sp, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    DeckButtons(decks, hasSpeaker, focus) { d -> ctx.act(d, "audio.deck", "play_favorite", buildJsonObject { put("favorite", f) }) }
                }
            }
        }
    }
}
