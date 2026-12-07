package com.breezone.app.widgets

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.glance.ColorFilter
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalContext
import androidx.glance.LocalSize
import androidx.glance.action.Action
import androidx.glance.action.ActionParameters
import androidx.glance.action.actionParametersOf
import androidx.glance.action.actionStartActivity
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.action.ActionCallback
import androidx.glance.appwidget.action.actionRunCallback
import androidx.glance.appwidget.action.actionStartActivity as startActivityIntent
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.state.updateAppWidgetState
import androidx.glance.background
import androidx.glance.color.ColorProvider
import androidx.glance.currentState
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxHeight
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import com.breezone.app.data.FzJson
import com.breezone.app.shared.R
import com.breezone.app.ui.theme.WidgetPalette
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.math.max

private fun color(pair: Pair<Color, Color>): ColorProvider = ColorProvider(day = pair.first, night = pair.second)

private val Background get() = color(WidgetPalette.background)
private val TextColor get() = color(WidgetPalette.text)
private val Muted get() = color(WidgetPalette.muted)
private val Primary get() = color(WidgetPalette.primary)
private val OnPrimary get() = color(WidgetPalette.onPrimary)
private val Button get() = color(WidgetPalette.button)

private fun WidgetTone.pair(): Pair<Color, Color> = when (this) {
    WidgetTone.Text, WidgetTone.White -> WidgetPalette.text
    WidgetTone.Muted -> WidgetPalette.muted
    WidgetTone.Primary -> WidgetPalette.primary
    WidgetTone.Solar, WidgetTone.Warning -> WidgetPalette.solar
    WidgetTone.Export, WidgetTone.Good -> WidgetPalette.export
    WidgetTone.Heat -> WidgetPalette.heat
    WidgetTone.Blue -> WidgetPalette.cool
    WidgetTone.Bad, WidgetTone.Red -> WidgetPalette.bad
}

private fun WidgetTone.provider() = color(pair())

private fun style(size: TextUnit = 13.sp, color: ColorProvider = TextColor, bold: Boolean = false) =
    TextStyle(color = color, fontSize = size, fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal)

private fun WidgetIcon.drawable() = when (this) {
    WidgetIcon.Light -> R.drawable.ic_widget_lightbulb
    WidgetIcon.Plug -> R.drawable.ic_widget_plug
    WidgetIcon.Charger -> R.drawable.ic_widget_plug_zap
    WidgetIcon.Shutter -> R.drawable.ic_widget_blinds
    WidgetIcon.Thermometer -> R.drawable.ic_widget_thermometer
    WidgetIcon.Wind -> R.drawable.ic_widget_wind
    WidgetIcon.Scene -> R.drawable.ic_widget_sparkles
    WidgetIcon.Euro -> R.drawable.ic_widget_euro
    WidgetIcon.Zap -> R.drawable.ic_widget_zap
    WidgetIcon.Sun -> R.drawable.ic_widget_sun
    WidgetIcon.Chart -> R.drawable.ic_widget_chart_line
}

private fun WidgetButtonKind.drawable() = when (this) {
    WidgetButtonKind.Power -> R.drawable.ic_widget_power
    WidgetButtonKind.Up -> R.drawable.ic_widget_chevron_up
    WidgetButtonKind.Stop -> R.drawable.ic_widget_square
    WidgetButtonKind.Down -> R.drawable.ic_widget_chevron_down
    WidgetButtonKind.Minus -> R.drawable.ic_widget_minus
    WidgetButtonKind.Plus -> R.drawable.ic_widget_plus
    WidgetButtonKind.Run -> R.drawable.ic_widget_play
}

private val ConfigKey = ActionParameters.Key<Int>("widget")
private val CommandKey = ActionParameters.Key<String>("command")
private val VersionKey = longPreferencesKey("version")

/**
 * The widget of the home screen: one element of the app, read from the server at each update and
 * laid out after the size the launcher gives it.
 */
class BreezoneWidget(val kind: WidgetKind) : GlanceAppWidget() {
    override val sizeMode = SizeMode.Exact

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val appWidgetId = GlanceAppWidgetManager(context).getAppWidgetId(id)
        provideContent {
            // Read again whenever the version of the widget changes (a choice, an action).
            val version = currentState(VersionKey) ?: 0L
            var shown by remember { mutableStateOf<Pair<WidgetConfig?, WidgetView?>?>(null) }
            LaunchedEffect(version) {
                val config = configOf(context, appWidgetId)
                val view = config?.let { c -> withTimeoutOrNull(15_000) { runCatching { api(c.serverId)?.let { loadWidget(it, c) } }.getOrNull() } }
                shown = config to view
            }
            val (config, view) = shown ?: (configOf(context, appWidgetId) to null)
            Frame(appWidgetId, configured = config != null) {
                when {
                    config == null -> Message(context.getString(R.string.widget_choose))
                    api(config.serverId) == null -> Message(context.getString(R.string.widget_sign_in))
                    shown == null -> Message(config.title)
                    view == null -> Message(context.getString(R.string.widget_unreachable, config.title))
                    else -> Content(view, appWidgetId)
                }
            }
        }
    }

    private fun configOf(context: Context, appWidgetId: Int) = WidgetStore.get(context, appWidgetId)?.resolved(kind.element)
}

/** Shows a widget again, read anew from its server. */
internal suspend fun BreezoneWidget.refresh(context: Context, id: GlanceId) {
    updateAppWidgetState(context, id) { it[VersionKey] = (it[VersionKey] ?: 0L) + 1 }
    update(context, id)
}

/** The card of a widget; a touch outside its buttons opens the app (or the choice, when not made). */
@Composable
private fun Frame(appWidgetId: Int, configured: Boolean, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val open = if (configured) {
        actionStartActivity(ComponentName(context.packageName, "com.breezone.app.MainActivity"))
    } else {
        startActivityIntent(
            Intent(context, WidgetConfigActivity::class.java)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId)
                .setData(Uri.parse("breezone-widget://$appWidgetId")),
        )
    }
    Box(GlanceModifier.fillMaxSize().background(Background).cornerRadius(22.dp).padding(10.dp).clickable(open)) { content() }
}

@Composable
private fun Message(text: String) {
    Box(GlanceModifier.fillMaxSize(), contentAlignment = Alignment.Center) { Text(text, style = style(12.sp, Muted)) }
}

private fun act(appWidgetId: Int, command: WidgetCommand): Action =
    actionRunCallback<WidgetAction>(actionParametersOf(ConfigKey to appWidgetId, CommandKey to FzJson.encodeToString(WidgetCommand.serializer(), command)))

@Composable
private fun RoundButton(button: WidgetButton, appWidgetId: Int, size: Dp = 32.dp) {
    val highlighted = button.kind == WidgetButtonKind.Power && button.on
    Box(
        GlanceModifier.size(size).cornerRadius(size / 2).background(if (highlighted) Primary else Button).clickable(act(appWidgetId, button.command)),
        contentAlignment = Alignment.Center,
    ) {
        Image(
            ImageProvider(button.kind.drawable()),
            contentDescription = button.label.ifBlank { null },
            modifier = GlanceModifier.size(size * 0.5f),
            colorFilter = ColorFilter.tint(if (highlighted) OnPrimary else TextColor),
        )
    }
}

/** A scene: a pill with its name. */
@Composable
private fun RunButton(button: WidgetButton, appWidgetId: Int, modifier: GlanceModifier) {
    Box(modifier.height(32.dp).cornerRadius(16.dp).background(Button).clickable(act(appWidgetId, button.command)).padding(horizontal = 10.dp), contentAlignment = Alignment.Center) {
        Text(button.label, style = style(12.sp), maxLines = 1)
    }
}

/** A window whose shutter is down [closed] %. */
@Composable
private fun Window(closed: Int, size: Dp = 32.dp, h: Dp = size * 0.85f) {
    Box(GlanceModifier.size(size, h).cornerRadius(6.dp).background(color(WidgetPalette.cool)).padding(2.dp)) {
        Box(GlanceModifier.fillMaxSize().cornerRadius(4.dp).background(Background)) {
            Column(GlanceModifier.fillMaxSize()) {
                if (closed > 0) Box(GlanceModifier.fillMaxWidth().height((h - 4.dp) * (closed.coerceIn(0, 100) / 100f)).background(TextColor)) {}
            }
        }
    }
}

@Composable
private fun Badge(view: WidgetView, size: Dp = 32.dp) {
    if (view.closed != null) return Window(view.closed, size)
    val icon = view.icon ?: return
    Box(GlanceModifier.size(size).cornerRadius(size / 3).background(Button), contentAlignment = Alignment.Center) {
        Image(ImageProvider(icon.drawable()), contentDescription = null, modifier = GlanceModifier.size(size * 0.55f), colorFilter = ColorFilter.tint(Primary))
    }
}

@Composable
private fun Caption(text: String) {
    if (text.isNotBlank()) Text(text, style = style(11.sp, Muted), maxLines = 1)
}

/** The Tempo colors (today, tomorrow) and their names. */
@Composable
private fun Dots(view: WidgetView, withText: Boolean) {
    if (view.dots.isEmpty()) return
    Row(verticalAlignment = Alignment.CenterVertically) {
        view.dots.forEachIndexed { i, tone ->
            if (i > 0) Text(if (withText) " " else " → ", style = style(11.sp, Muted))
            Box(GlanceModifier.size(8.dp).cornerRadius(4.dp).background(tone.provider())) {}
        }
        if (withText && view.dotsText != null) {
            Spacer(GlanceModifier.width(4.dp))
            Text(view.dotsText, style = style(11.sp, Muted), maxLines = 1)
        }
    }
}

/** The day's prices: the cheapest stretches in green, the others in yellow. */
@Composable
private fun Strip(view: WidgetView, width: Dp, height: Dp = 6.dp) {
    if (view.strip.isEmpty()) return
    val total = view.strip.sumOf { it.weight }.takeIf { it > 0 } ?: return
    Row(GlanceModifier.fillMaxWidth().height(height).cornerRadius(height / 2)) {
        view.strip.forEach { p ->
            Box(GlanceModifier.width(width * (p.weight / total).toFloat()).height(height).background(color(if (p.cheap) WidgetPalette.export else WidgetPalette.solar))) {}
        }
    }
}

/** The curve or the bars of a widget, drawn in a bitmap (Glance draws no shape of its own). */
@Composable
private fun Chart(view: WidgetView, width: Dp, height: Dp) {
    if (view.curve.size < 2 && view.bars.isEmpty()) return
    val context = LocalContext.current
    val bitmap = remember(view, width, height) { chartBitmap(context, view, width, height) } ?: return
    Image(ImageProvider(bitmap), contentDescription = null, modifier = GlanceModifier.size(width, height))
}

private fun chartBitmap(context: Context, view: WidgetView, width: Dp, height: Dp): Bitmap? {
    val density = context.resources.displayMetrics.density
    val w = (width.value * density).toInt().coerceIn(8, 900)
    val h = (height.value * density).toInt().coerceIn(8, 600)
    val night = (context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    fun argb(tone: WidgetTone) = tone.pair().let { if (night) it.second else it.first }.toArgb()
    val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bmp)
    val stroke = 2f * density
    if (view.bars.isNotEmpty()) {
        val top = view.bars.maxOrNull()?.takeIf { it > 0 } ?: 1.0
        val gap = 3f * density
        val bw = (w - gap * (view.bars.size - 1)) / view.bars.size
        val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = argb(view.barsTone) }
        view.bars.forEachIndexed { i, v ->
            val bh = max(stroke, (v / top * h).toFloat())
            val x = i * (bw + gap)
            canvas.drawRoundRect(RectF(x, h - bh, x + bw, h.toFloat() + 4 * density), 2 * density, 2 * density, paint)
        }
        return bmp
    }
    val all = view.curve + view.curve2
    val lo = all.min()
    val hi = all.max().let { if (it - lo < 1e-6) lo + 1 else it }
    val base = if (view.fromZero) minOf(0.0, lo) else lo - (hi - lo) * 0.15
    fun path(points: List<Double>): Path = Path().apply {
        points.forEachIndexed { i, v ->
            val x = i * (w - 1f) / (points.size - 1)
            val y = (h - stroke) - ((v - base) / (hi - base) * (h - 2 * stroke)).toFloat()
            if (i == 0) moveTo(x, y) else lineTo(x, y)
        }
    }
    val tone = argb(view.curveTone)
    val line = path(view.curve)
    val area = Path(line).apply { lineTo(w.toFloat(), h.toFloat()); lineTo(0f, h.toFloat()); close() }
    canvas.drawPath(area, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = tone; alpha = 50 })
    canvas.drawPath(line, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = tone; style = Paint.Style.STROKE; strokeWidth = stroke; strokeJoin = Paint.Join.ROUND })
    if (view.curve2.size >= 2) {
        canvas.drawPath(path(view.curve2), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = argb(WidgetTone.Primary); style = Paint.Style.STROKE; strokeWidth = stroke; strokeJoin = Paint.Join.ROUND })
    }
    return bmp
}

/** The figures of the energy now, side by side. */
@Composable
private fun Cells(view: WidgetView, max: Int) {
    Row(GlanceModifier.fillMaxWidth()) {
        view.cells.take(max).forEach { c ->
            Column(GlanceModifier.defaultWeight()) {
                Text(c.label, style = style(11.sp, Muted), maxLines = 1)
                Text(c.value, style = style(15.sp, c.tone.provider(), bold = true), maxLines = 1)
            }
        }
    }
}

@Composable
private fun Buttons(view: WidgetView, appWidgetId: Int, size: Dp = 30.dp) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        view.buttons.forEachIndexed { i, b ->
            if (i > 0) Spacer(GlanceModifier.width(5.dp))
            RoundButton(b, appWidgetId, size)
        }
    }
}

/** The widget, laid out after its size: 1×1, a row (2×1) or a square (2×2 and more). */
@Composable
private fun Content(view: WidgetView, appWidgetId: Int) {
    val size = LocalSize.current
    val inner = size.width - 20.dp
    val scenes = view.buttons.isNotEmpty() && view.buttons.all { it.kind == WidgetButtonKind.Run } && view.value == null
    // A row of cells is 100 to 120 dp high depending on the launcher; two rows are well above.
    when {
        scenes -> Scenes(view, appWidgetId, size.height >= 130.dp)
        size.width < 100.dp -> Tiny(view, appWidgetId)
        size.height < 130.dp -> Wide(view, appWidgetId, inner)
        else -> Square(view, appWidgetId, inner, size.height - 20.dp)
    }
}

@Composable
private fun Tiny(view: WidgetView, appWidgetId: Int) {
    Column(GlanceModifier.fillMaxSize()) {
        if (view.caption.isNotBlank()) Caption(view.caption) else Badge(view, 24.dp)
        // Without a caption the value is the name of the device, often longer than a number.
        Text(view.value ?: view.cells.firstOrNull()?.value ?: "", style = style(if (view.caption.isBlank()) 13.sp else 15.sp, view.valueTone.provider(), bold = true), maxLines = 1)
        Spacer(GlanceModifier.defaultWeight())
        when {
            view.main != null -> RoundButton(view.main, appWidgetId, 28.dp)
            view.dots.isNotEmpty() -> Dots(view, withText = false)
            view.sub != null -> Text(view.sub, style = style(11.sp, view.subTone.provider()), maxLines = 1)
        }
    }
}

@Composable
private fun Wide(view: WidgetView, appWidgetId: Int, inner: Dp) {
    Column(GlanceModifier.fillMaxSize()) {
        when {
            view.cells.isNotEmpty() -> {
                Caption(view.caption)
                Spacer(GlanceModifier.defaultWeight())
                Cells(view, if (inner < 200.dp) 3 else 4)
            }
            view.strip.isNotEmpty() || view.dots.isNotEmpty() -> {
                Caption(view.caption)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(view.value ?: "", style = style(16.sp, bold = true), maxLines = 1)
                    view.sub?.let { Text("  $it", style = style(11.sp, Muted), maxLines = 1) }
                }
                Dots(view, withText = true)
                Spacer(GlanceModifier.defaultWeight())
                Strip(view, inner)
            }
            view.bars.isNotEmpty() -> {
                Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Column(GlanceModifier.defaultWeight()) { Caption(view.caption) }
                    Text(view.value ?: "", style = style(12.sp, view.valueTone.provider(), bold = true), maxLines = 1)
                }
                Spacer(GlanceModifier.height(4.dp))
                Chart(view, inner, 34.dp)
            }
            view.curve.size >= 2 && view.buttons.isEmpty() -> {
                Caption(view.caption)
                Row(GlanceModifier.fillMaxWidth().defaultWeight(), verticalAlignment = Alignment.Bottom) {
                    Text(view.value ?: "", style = style(17.sp, view.valueTone.provider(), bold = true), maxLines = 1)
                    Spacer(GlanceModifier.width(8.dp))
                    Chart(view, (inner - 70.dp).coerceAtLeast(30.dp), 30.dp)
                }
            }
            // A narrow row keeps all the buttons of a shutter on a line of their own.
            view.buttons.size > 1 && inner < 200.dp -> {
                Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Column(GlanceModifier.defaultWeight()) {
                        Caption(view.caption)
                        Text(listOfNotNull(view.value, view.sub).joinToString(" · "), style = style(13.sp, view.valueTone.provider(), bold = true), maxLines = 1)
                    }
                    view.closed?.let { Window(it, 22.dp) }
                }
                Spacer(GlanceModifier.defaultWeight())
                Row(GlanceModifier.fillMaxWidth()) {
                    Spacer(GlanceModifier.defaultWeight())
                    Buttons(view, appWidgetId, 30.dp)
                }
            }
            else -> Row(GlanceModifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                Badge(view)
                Spacer(GlanceModifier.width(8.dp))
                Column(GlanceModifier.defaultWeight()) {
                    Caption(view.caption)
                    Text(view.value ?: "", style = style(13.sp, view.valueTone.provider(), bold = true), maxLines = 1)
                    view.sub?.let { Text(it, style = style(11.sp, view.subTone.provider()), maxLines = 1) }
                }
                // Three buttons need room; a narrow row keeps the main one.
                if (view.buttons.size > 1 && inner >= 200.dp) Buttons(view, appWidgetId) else view.main?.let { RoundButton(it, appWidgetId) }
            }
        }
    }
}

@Composable
private fun Square(view: WidgetView, appWidgetId: Int, inner: Dp, innerHeight: Dp) {
    Column(GlanceModifier.fillMaxSize()) {
        Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.Top) {
            Column(GlanceModifier.defaultWeight()) {
                Caption(view.caption)
                Text(view.value ?: "", style = style(20.sp, view.valueTone.provider(), bold = true), maxLines = 1)
                view.sub?.let { Text(it, style = style(11.sp, view.subTone.provider()), maxLines = 2) }
                Dots(view, withText = true)
            }
            if (view.closed == null && view.curve.isEmpty() && view.bars.isEmpty() && view.strip.isEmpty() && view.cells.isEmpty()) Badge(view)
        }
        // The window of a shutter takes the room between its name and its buttons.
        view.closed?.let {
            Spacer(GlanceModifier.height(6.dp))
            Window(it, inner, (innerHeight - 110.dp).coerceAtLeast(20.dp))
        }
        if (view.cells.isNotEmpty()) {
            Spacer(GlanceModifier.height(6.dp))
            Cells(view, 2)
            if (view.cells.size > 2) Cells(view.copy(cells = view.cells.drop(2)), 2)
        }
        Spacer(GlanceModifier.defaultWeight())
        val chartHeight = (innerHeight - 70.dp).coerceIn(24.dp, 120.dp)
        Chart(view, inner, chartHeight)
        Strip(view, inner, 8.dp)
        if (view.buttons.isNotEmpty()) {
            Spacer(GlanceModifier.height(6.dp))
            Row(GlanceModifier.fillMaxWidth()) {
                Spacer(GlanceModifier.defaultWeight())
                Buttons(view, appWidgetId, 32.dp)
            }
        }
    }
}

/** Scenes: pills with their names, two by row. */
@Composable
private fun Scenes(view: WidgetView, appWidgetId: Int, tall: Boolean) {
    Column(GlanceModifier.fillMaxSize()) {
        Caption(view.caption)
        view.sub?.let { Text(it, style = style(12.sp, Muted)) }
        Spacer(GlanceModifier.height(4.dp))
        view.buttons.take(if (tall) 4 else 2).chunked(2).forEach { row ->
            Row(GlanceModifier.fillMaxWidth().padding(bottom = 5.dp)) {
                row.forEachIndexed { i, b ->
                    if (i > 0) Spacer(GlanceModifier.width(5.dp))
                    RunButton(b, appWidgetId, GlanceModifier.defaultWeight())
                }
            }
        }
    }
}

class WidgetAction : ActionCallback {
    override suspend fun onAction(context: Context, glanceId: GlanceId, parameters: ActionParameters) {
        val appWidgetId = parameters[ConfigKey] ?: return
        val kind = kindOf(context, appWidgetId) ?: return
        val config = WidgetStore.get(context, appWidgetId)?.resolved(kind.element) ?: return
        val command = parameters[CommandKey]?.let { runCatching { FzJson.decodeFromString(WidgetCommand.serializer(), it) }.getOrNull() } ?: return
        val api = api(config.serverId) ?: return
        val _ = runCatching { command.run(api, config) }
        BreezoneWidget(kind).refresh(context, glanceId)
    }
}

// ---------------------------------------------------------------------------------------
// Receivers: one per entry of the launcher's list (the widgets already placed keep theirs)
// ---------------------------------------------------------------------------------------

abstract class BreezoneWidgetReceiver(kind: WidgetKind) : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = BreezoneWidget(kind)

    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        super.onDeleted(context, appWidgetIds)
        appWidgetIds.forEach { WidgetStore.remove(context, it) }
    }
}

class ZoneWidgetReceiver : BreezoneWidgetReceiver(WidgetKind.Zone)
class EnergyWidgetReceiver : BreezoneWidgetReceiver(WidgetKind.Energy)
class PriceWidgetReceiver : BreezoneWidgetReceiver(WidgetKind.Price)
class DeviceWidgetReceiver : BreezoneWidgetReceiver(WidgetKind.Device)
class ScenesWidgetReceiver : BreezoneWidgetReceiver(WidgetKind.Scenes)

internal fun kindOf(context: Context, appWidgetId: Int): WidgetKind? = when (AppWidgetManager.getInstance(context).getAppWidgetInfo(appWidgetId)?.provider?.className) {
    ZoneWidgetReceiver::class.java.name -> WidgetKind.Zone
    EnergyWidgetReceiver::class.java.name -> WidgetKind.Energy
    PriceWidgetReceiver::class.java.name -> WidgetKind.Price
    DeviceWidgetReceiver::class.java.name -> WidgetKind.Device
    ScenesWidgetReceiver::class.java.name -> WidgetKind.Scenes
    else -> null
}

/** Shows the widgets again after the app changed something (a command, a sign-in). */
suspend fun refreshWidgets(context: Context) {
    val manager = GlanceAppWidgetManager(context)
    WidgetKind.entries.forEach { k ->
        val widget = BreezoneWidget(k)
        val receiver = when (k) {
            WidgetKind.Zone -> ZoneWidgetReceiver::class.java
            WidgetKind.Energy -> EnergyWidgetReceiver::class.java
            WidgetKind.Price -> PriceWidgetReceiver::class.java
            WidgetKind.Device -> DeviceWidgetReceiver::class.java
            WidgetKind.Scenes -> ScenesWidgetReceiver::class.java
        }
        val _ = runCatching {
            val ids = AppWidgetManager.getInstance(context).getAppWidgetIds(ComponentName(context, receiver))
            ids.forEach { widget.refresh(context, manager.getGlanceIdBy(it)) }
        }
    }
}
