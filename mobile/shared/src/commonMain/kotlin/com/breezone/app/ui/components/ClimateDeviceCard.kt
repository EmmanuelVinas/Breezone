package com.breezone.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.ClimateZoneMode
import com.breezone.app.data.ClimateZoneState
import com.breezone.app.data.CommandStatus
import com.breezone.app.data.DeviceView
import com.breezone.app.data.GenericSensorState
import com.breezone.app.resources.*
import com.breezone.app.ui.decimalSeparator
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import com.breezone.app.ui.theme.TempStyle
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import org.jetbrains.compose.resources.stringResource
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.roundToLong

/** Modules whose devices are not switched on or off from Breezone yet: their state shows as a chip. */
private val NO_TOGGLE = setOf("hoben")

private val Shape = RoundedCornerShape(26.dp)

/** What a sensor of the same source shows ("Combustion", "60 %"). */
fun sensorValue(d: DeviceView): String? {
    val s = d.stateAs(GenericSensorState.serializer()) ?: return null
    s.text?.takeIf { it.isNotBlank() }?.let { return it }
    val v = s.value ?: return null
    val tenths = (v * 10).roundToLong()
    val number = if (tenths % 10 == 0L) (tenths / 10).toString() else "${tenths / 10}${decimalSeparator()}${abs(tenths % 10)}"
    return listOfNotNull(number, s.unit?.takeIf { it.isNotBlank() }).joinToString(" ")
}

/**
 * A heating or cooling device of a module (a pellet stove) on the Confort thermique page: the
 * look of a zone over the full width, with the readings of the other devices of its source.
 */
@Composable
fun ClimateDeviceCard(
    device: DeviceView,
    sensors: List<DeviceView>,
    status: CommandStatus?,
    onToggle: (Boolean) -> Unit,
    onSetpoint: (Double) -> Unit,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    trend: List<List<Double>>? = null,
) {
    val s = device.stateAs(ClimateZoneState.serializer()) ?: ClimateZoneState()
    val tone = when {
        !s.on -> Fz.colors.muted
        s.mode == ClimateZoneMode.Cooling -> Fz.colors.cool
        else -> Fz.colors.heat
    }
    val usable = device.usable
    val currentSetpoint by rememberUpdatedState(s.setpoint)
    val currentCommit by rememberUpdatedState(onSetpoint)
    var draft by remember(device.id) { mutableStateOf<Double?>(null) }
    LaunchedEffect(device.id) {
        snapshotFlow { draft }.collectLatest { pending ->
            if (pending != null) {
                delay(700)
                draft = null
                if (pending != currentSetpoint) currentCommit(pending)
            }
        }
    }
    val value = draft ?: s.setpoint ?: 20.0
    val nudge = { delta: Double -> draft = (((value + delta) * 2).roundToInt() / 2.0).coerceIn(5.0, 30.0) }
    val readings = sensors.mapNotNull { d -> sensorValue(d)?.let { d.name to it } }
    val card = Fz.colors.card

    Column(
        modifier
            .fillMaxWidth()
            .clip(Shape)
            .background(if (s.on) Brush.linearGradient(listOf(tone.copy(alpha = 0.16f), card)) else Brush.linearGradient(listOf(card, card)))
            .border(1.dp, if (s.on) tone.copy(alpha = 0.55f) else MaterialTheme.colorScheme.outlineVariant, Shape)
            .clickable(onClick = onClick)
            .padding(16.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Column(Modifier.weight(1f)) {
                Text(device.name, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    when {
                        !device.available -> Text(stringResource(Res.string.climate_device_unavailable), color = Fz.colors.muted, fontSize = 13.sp)
                        s.on -> {
                            Icon(FzIcons.Flame, null, tint = tone, modifier = Modifier.size(13.dp))
                            Spacer(Modifier.width(4.dp))
                            Text(
                                stringResource(if (s.demand) Res.string.zone_demand else Res.string.climate_device_on),
                                color = tone,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Medium,
                            )
                        }
                        else -> Text(stringResource(Res.string.climate_device_off), color = Fz.colors.muted, fontSize = 13.sp)
                    }
                }
            }
            CommandIndicator(status, Modifier.padding(end = 6.dp))
            if (device.source in NO_TOGGLE) {
                Pill(
                    stringResource(if (s.on) Res.string.climate_device_on else Res.string.climate_device_off),
                    leading = { Icon(FzIcons.Power, null, Modifier.size(12.dp)) },
                    dark = false,
                )
            } else {
                Switch(
                    checked = s.on,
                    onCheckedChange = onToggle,
                    enabled = usable,
                    modifier = Modifier.height(28.dp),
                    colors = SwitchDefaults.colors(checkedTrackColor = MaterialTheme.colorScheme.primary),
                )
            }
        }
        if (trend != null && trend.size > 1) {
            Spacer(Modifier.height(8.dp))
            Sparkline(trend, if (s.on) tone else Fz.colors.muted.copy(alpha = 0.7f), Modifier.fillMaxWidth().height(28.dp))
        }
        Spacer(Modifier.height(8.dp))
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
            Text(formatTemp(s.roomTemp), style = TempStyle, fontSize = 40.sp, letterSpacing = (-1).sp, modifier = Modifier.weight(1f))
            if (s.setpoint != null) {
                Row(
                    Modifier
                        .width(150.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.6f))
                        .alpha(if (s.on) 1f else 0.6f),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    IconButton(onClick = { nudge(-0.5) }, enabled = usable, modifier = Modifier.size(40.dp)) {
                        Icon(FzIcons.Minus, stringResource(Res.string.common_lower), Modifier.size(18.dp))
                    }
                    Text(
                        formatTemp(value),
                        style = TempStyle,
                        fontSize = 17.sp,
                        color = if (draft != null) tone else MaterialTheme.colorScheme.onSurface,
                    )
                    IconButton(onClick = { nudge(0.5) }, enabled = usable, modifier = Modifier.size(40.dp)) {
                        Icon(FzIcons.Plus, stringResource(Res.string.common_raise), Modifier.size(18.dp))
                    }
                }
            }
        }
        if (readings.isNotEmpty()) {
            Spacer(Modifier.height(10.dp))
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                readings.forEach { (name, text) ->
                    Row(Modifier.fillMaxWidth()) {
                        Text(name, color = Fz.colors.muted, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
                        Text(text, fontSize = 13.sp, fontWeight = FontWeight.Medium)
                    }
                }
            }
        }
    }
}
