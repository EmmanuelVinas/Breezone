package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SheetValue
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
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
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.Automation
import com.breezone.app.data.Hub
import com.breezone.app.data.Installation
import com.breezone.app.data.Routine
import com.breezone.app.data.Timer
import com.breezone.app.data.TimerInput
import com.breezone.app.data.ZoneCommand
import com.breezone.app.resources.*
import com.breezone.app.ui.clock
import com.breezone.app.ui.daysText
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.nowSeconds
import com.breezone.app.ui.relativeTime
import com.breezone.app.ui.scheduleText
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.getString
import org.jetbrains.compose.resources.stringArrayResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

private val DELAYS = listOf(30L, 60L, 120L, 240L, 480L)
private val ALL_DAYS = (1..7).toList()

/** The timers of an installation: those on its zones, on every installation, on devices or a scene. */
fun timersOf(timers: List<Timer>, inst: Installation) =
    timers.filter { it.kind in setOf("all", "device", "devices", "scene") || it.installationId == inst.id }

/** The time or sun trigger of an automation that starts this scene, if it does. */
fun sceneTrigger(a: Automation, sceneId: Long): JsonObject? {
    if (!a.enabled) return null
    val starts = a.actions.any { it["kind"]?.jsonPrimitive?.contentOrNull == "scene" && it["routine_id"]?.jsonPrimitive?.longOrNull == sceneId }
    if (!starts) return null
    return a.triggers.firstOrNull { it["kind"]?.jsonPrimitive?.contentOrNull in setOf("time", "sun") }
}

/** The days and time of a trigger, or its days and sun event, in words. */
@Composable
fun triggerText(trigger: JsonObject): String {
    val days = trigger["days"]?.jsonArray?.map { it.jsonPrimitive.int }.orEmpty().ifEmpty { ALL_DAYS }
    return when (trigger["kind"]?.jsonPrimitive?.contentOrNull) {
        "time" -> scheduleText(days, trigger["time"]?.jsonPrimitive?.contentOrNull)
        else -> {
            val label = daysText(days)
            val event = trigger["event"]?.jsonPrimitive?.contentOrNull
            stringResource(if (event == "sunrise") Res.string.later_at_sunrise else Res.string.later_at_sunset, label)
        }
    }
}

@Composable
private fun Pill(icon: ImageVector, text: String, color: Color) {
    Row(
        Modifier.clip(RoundedCornerShape(50)).background(color.copy(alpha = 0.14f)).padding(horizontal = 8.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        Icon(icon, null, Modifier.size(12.dp), tint = color)
        Text(text, fontSize = 12.sp, color = color)
    }
}

/** The pills of a scene: its timers waiting, and the automations starting it. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ScenePills(timers: List<Timer>, triggers: List<JsonObject>) {
    if (timers.isEmpty() && triggers.isEmpty()) return
    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        timers.forEach { Pill(FzIcons.Hourglass, relativeTime(it.runAt), Fz.colors.warning) }
        triggers.forEach { t ->
            val sun = t["kind"]?.jsonPrimitive?.contentOrNull == "sun"
            Pill(if (sun) FzIcons.Sun else FzIcons.CalendarClock, triggerText(t).replaceFirstChar { it.lowercase() }, MaterialTheme.colorScheme.primary)
        }
    }
}

/** "Minuteries": what waits, with Annuler, and « Nouvelle ». */
@Composable
fun TimersCard(timers: List<Timer>, onCancel: (Timer) -> Unit, onNew: (() -> Unit)?) {
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(FzIcons.Hourglass, null, Modifier.size(18.dp))
            Spacer(Modifier.size(8.dp))
            Text(stringResource(Res.string.timers_title), fontSize = 17.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
            if (onNew != null) IconTextButton(FzIcons.Plus, stringResource(Res.string.timers_new), onNew, MaterialTheme.colorScheme.primary)
        }
        if (timers.isEmpty()) Caption(stringResource(Res.string.timers_empty))
        timers.forEach { t ->
            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                val (icon, tint) = when (t.kind) {
                    "scene" -> FzIcons.Sparkles to Fz.colors.fan
                    "device", "devices" -> FzIcons.Power to MaterialTheme.colorScheme.primary
                    else -> FzIcons.Thermometer to Fz.colors.heat
                }
                Icon(icon, null, Modifier.size(20.dp), tint = tint)
                Spacer(Modifier.size(12.dp))
                Column(Modifier.weight(1f)) {
                    Text(t.label, maxLines = 2)
                    Caption(stringResource(Res.string.timers_when, relativeTime(t.runAt), clock(t.runAt)))
                }
                TextButton(onClick = { onCancel(t) }) { Text(stringResource(Res.string.common_cancel), color = MaterialTheme.colorScheme.error) }
            }
        }
    }
}

private enum class When { Once, Weekly }

private enum class Fixed(val kind: String, val event: String?) { Time("time", null), Sunrise("sun", "sunrise"), Sunset("sun", "sunset") }

/** A target of a new timer: a scene, or the zones of the installation. */
private data class Target(val key: String, val label: String, val json: JsonObject, val scene: Routine?)

/**
 * "Plus tard": once (a timer) or every week (an automation starting the scene). With no [scene], the
 * target is chosen too: a scene, the installation or one of its zones.
 */
@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun LaterSheet(serverId: String, inst: Installation, scenes: List<Routine>, scene: Routine?, canSchedule: Boolean, onDismiss: () -> Unit, onDone: () -> Unit) {
    val hub = koinInject<Hub>()
    val scope = rememberCoroutineScope()
    val whole = stringResource(Res.string.later_whole, inst.name)
    val targets = remember(scenes, inst, scene) {
        if (scene != null) {
            listOf(Target("scene:${scene.id}", scene.name, sceneTarget(scene.id), scene))
        } else {
            scenes.map { Target("scene:${it.id}", it.name, sceneTarget(it.id), it) } +
                Target("inst", whole, buildJsonObject { put("kind", "installation"); put("installation_id", inst.id) }, null) +
                inst.zones.map { z ->
                    Target(
                        "zone:${z.systemId}:${z.zoneId}",
                        z.name,
                        buildJsonObject {
                            put("kind", "zone")
                            put("installation_id", inst.id)
                            put("system_id", z.systemId)
                            put("zone_id", z.zoneId)
                        },
                        null,
                    )
                }
        }
    }
    var targetKey by remember { mutableStateOf(targets.firstOrNull()?.key) }
    val target = targets.firstOrNull { it.key == targetKey }
    var mode by remember { mutableStateOf(When.Once) }
    var delay by remember { mutableStateOf(120L) }
    var switchOn by remember { mutableStateOf(false) }
    var fixed by remember { mutableStateOf(Fixed.Time) }
    var time by remember { mutableStateOf("07:30") }
    var days by remember { mutableStateOf(setOf(1, 2, 3, 4, 5)) }
    var pickTime by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val weekly = mode == When.Weekly && target?.scene != null

    val trigger = buildJsonObject {
        put("kind", fixed.kind)
        if (fixed == Fixed.Time) put("time", time) else {
            put("event", fixed.event)
            put("offset_minutes", 0)
        }
        put("days", buildJsonArray { if (days.size < 7) days.sorted().forEach { add(JsonPrimitive(it)) } })
    }
    val name = target?.scene?.let { "${it.name} · ${triggerText(trigger).replaceFirstChar { c -> c.lowercase() }}" }

    fun submit() {
        val t = target ?: return
        busy = true
        scope.launch {
            val api = hub.api(serverId)
            val ok = if (weekly) {
                hub.attempt {
                    api?.createAutomation(
                        buildJsonObject {
                            put("name", name)
                            put("enabled", true)
                            put("triggers", buildJsonArray { add(trigger) })
                            put("actions", buildJsonArray { add(buildJsonObject { put("kind", "scene"); put("routine_id", t.scene!!.id) }) })
                        },
                    )
                }?.let { hub.notify(getString(Res.string.later_created, it.name)) }
            } else {
                val command = if (t.scene == null) ZoneCommand(on = switchOn) else null
                hub.attempt { api?.createTimer(TimerInput(delay, t.json, command)) }?.let { hub.notify(getString(Res.string.timers_created, it.label)) }
            }
            busy = false
            if (ok != null) onDone()
        }
    }

    val sheet = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheet) {
        Column(
            Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(
                if (scene != null) stringResource(Res.string.later_title, scene.name) else stringResource(Res.string.later_new_title),
                style = MaterialTheme.typography.titleLarge,
            )
            if (scene == null) {
                Caption(stringResource(Res.string.later_target))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    targets.forEach { t ->
                        FilterChip(
                            selected = t.key == targetKey,
                            onClick = { targetKey = t.key },
                            label = { Text(t.label) },
                            leadingIcon = if (t.scene != null) ({ Icon(FzIcons.Sparkles, null, Modifier.size(16.dp), tint = Fz.colors.fan) }) else null,
                        )
                    }
                }
            }
            if (target?.scene != null && canSchedule) {
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                    listOf(When.Once to Res.string.later_once, When.Weekly to Res.string.later_weekly).forEachIndexed { i, (m, label) ->
                        SegmentedButton(mode == m, { mode = m }, SegmentedButtonDefaults.itemShape(i, 2)) { Text(stringResource(label)) }
                    }
                }
            }
            if (!weekly) {
                if (target != null && target.scene == null) {
                    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
                        listOf(false to Res.string.routine_editor_switch_off, true to Res.string.routine_editor_switch_on).forEachIndexed { i, (on, label) ->
                            SegmentedButton(switchOn == on, { switchOn = on }, SegmentedButtonDefaults.itemShape(i, 2)) { Text(stringResource(label)) }
                        }
                    }
                }
                Caption(stringResource(Res.string.later_in))
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    DELAYS.forEach { m ->
                        FilterChip(
                            selected = delay == m,
                            onClick = { delay = m },
                            label = { Text(if (m < 60) stringResource(Res.string.later_minutes, m.toInt()) else stringResource(Res.string.later_hours, (m / 60).toInt())) },
                        )
                    }
                }
                Caption(stringResource(Res.string.later_leaves_at, clock(nowSeconds() + delay * 60)))
            } else {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(Fixed.Time to Res.string.later_fixed, Fixed.Sunrise to Res.string.later_sunrise, Fixed.Sunset to Res.string.later_sunset).forEach { (f, label) ->
                        FilterChip(selected = fixed == f, onClick = { fixed = f }, label = { Text(stringResource(label)) })
                    }
                }
                if (fixed == Fixed.Time) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(stringResource(Res.string.later_time), Modifier.weight(1f))
                        OutlinedButton(onClick = { pickTime = true }, shape = Fz.shapes.button) { Text(time, fontSize = 18.sp) }
                    }
                }
                val short = stringArrayResource(Res.array.days_short)
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    (1..7).forEach { d ->
                        val on = d in days
                        FilterChip(selected = on, onClick = { days = if (on) days - d else days + d }, label = { Text(short[d - 1]) })
                    }
                }
                Caption(stringResource(Res.string.later_creates))
            }
            Button(
                onClick = ::submit,
                enabled = !busy && target != null && (!weekly || days.isNotEmpty()),
                shape = Fz.shapes.button,
                modifier = Modifier.fillMaxWidth().height(50.dp),
            ) {
                Icon(if (weekly) FzIcons.CalendarClock else FzIcons.Hourglass, null, Modifier.size(18.dp))
                Spacer(Modifier.size(8.dp))
                Text(stringResource(if (weekly) Res.string.later_create else Res.string.later_schedule))
            }
            Spacer(Modifier.height(16.dp))
        }
    }

    if (pickTime) {
        val (h, m) = time.split(":").map { it.toIntOrNull() ?: 0 }.let { it.getOrElse(0) { 7 } to it.getOrElse(1) { 0 } }
        val picker = rememberTimePickerState(initialHour = h, initialMinute = m, is24Hour = true)
        AlertDialog(
            onDismissRequest = { pickTime = false },
            text = { TimePicker(picker) },
            confirmButton = {
                TextButton(onClick = {
                    time = "${picker.hour.toString().padStart(2, '0')}:${picker.minute.toString().padStart(2, '0')}"
                    pickTime = false
                }) { Text(stringResource(Res.string.common_ok)) }
            },
            dismissButton = { TextButton(onClick = { pickTime = false }) { Text(stringResource(Res.string.common_cancel)) } },
        )
    }
}

private fun sceneTarget(id: Long) = buildJsonObject {
    put("kind", "scene")
    put("routine_id", id)
}

/** The hourglass of a scene card. */
@Composable
fun LaterButton(onClick: () -> Unit) {
    IconButton(onClick = onClick) { Icon(FzIcons.Hourglass, stringResource(Res.string.later_button), Modifier.size(18.dp)) }
}
