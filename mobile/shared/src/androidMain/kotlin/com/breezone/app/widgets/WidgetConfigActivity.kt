package com.breezone.app.widgets

import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.lifecycle.lifecycleScope
import com.breezone.app.resources.*
import com.breezone.app.ui.components.IconBadge
import com.breezone.app.ui.home.highlighted
import com.breezone.app.ui.home.matches
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.BreezoneTheme
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource

/** A choice of the list, with the server it comes from when there are several. */
private data class Entry(val choice: WidgetChoice, val server: String?)

private fun WidgetIcon.vector(): ImageVector = when (this) {
    WidgetIcon.Light -> FzIcons.Lightbulb
    WidgetIcon.Plug -> FzIcons.Plug
    WidgetIcon.Charger -> FzIcons.PlugZap
    WidgetIcon.Shutter -> FzIcons.Blinds
    WidgetIcon.Thermometer -> FzIcons.Thermometer
    WidgetIcon.Wind -> FzIcons.Wind
    WidgetIcon.Scene -> FzIcons.Sparkles
    WidgetIcon.Euro -> FzIcons.Euro
    WidgetIcon.Zap -> FzIcons.Zap
    WidgetIcon.Sun -> FzIcons.Sun
    WidgetIcon.Chart -> FzIcons.ChartLine
}

private fun WidgetGroup.label(): StringResource = when (this) {
    WidgetGroup.Devices -> Res.string.widget_group_devices
    WidgetGroup.Groups -> Res.string.widget_group_groups
    WidgetGroup.Measures -> Res.string.widget_group_measures
    WidgetGroup.Cards -> Res.string.widget_group_cards
    WidgetGroup.Scenes -> Res.string.widget_group_scenes
}

private fun WidgetCategory.label(): StringResource = when (this) {
    WidgetCategory.Climate -> Res.string.house_climate
    WidgetCategory.Energy -> Res.string.house_energy
    WidgetCategory.Lights -> Res.string.house_lights
    WidgetCategory.Shutters -> Res.string.house_shutters
    WidgetCategory.Charging -> Res.string.house_charging
    WidgetCategory.Scenes -> Res.string.widget_scenes
    WidgetCategory.Other -> Res.string.kind_other
}

/** Chooses the element a widget shows, when it is placed (or reconfigured) on the home screen. */
class WidgetConfigActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val appWidgetId = intent?.extras?.getInt(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID) ?: AppWidgetManager.INVALID_APPWIDGET_ID
        // Leaving without a choice removes the widget.
        setResult(RESULT_CANCELED, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId))
        val kind = kindOf(this, appWidgetId)
        if (appWidgetId == AppWidgetManager.INVALID_APPWIDGET_ID || kind == null) {
            finish()
            return
        }
        val pick = { c: WidgetConfig ->
            WidgetStore.set(this, appWidgetId, c)
            lifecycleScope.launch {
                val _ = runCatching { BreezoneWidget(kind).refresh(this@WidgetConfigActivity, GlanceAppWidgetManager(this@WidgetConfigActivity).getGlanceIdBy(appWidgetId)) }
                setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId))
                finish()
            }
            Unit
        }
        setContent {
            BreezoneTheme {
                Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
                    var entries by remember { mutableStateOf<List<Entry>?>(null) }
                    LaunchedEffect(Unit) { entries = load() }
                    Picker(entries, kind.category, kind.element, pick)
                }
            }
        }
    }

    /** Everything a widget can show, on every server the app is signed in to. */
    private suspend fun load(): List<Entry> = coroutineScope {
        val servers = hub().servers.value
        servers.map { s ->
            async {
                val api = api(s.account.id) ?: return@async emptyList()
                val label = s.account.label.ifBlank { api.base }.takeIf { servers.size > 1 }
                runCatching { widgetChoices(api, s.account.id) }.getOrDefault(emptyList()).map { Entry(it, label) }
            }
        }.awaitAll().flatten()
    }
}

@Composable
private fun Picker(entries: List<Entry>?, first: WidgetCategory?, preferred: WidgetElement, pick: (WidgetConfig) -> Unit) {
    var query by remember { mutableStateOf("") }
    var filter by remember { mutableStateOf(first) }
    Column(Modifier.safeDrawingPadding().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(stringResource(Res.string.widget_picker_title), style = MaterialTheme.typography.headlineSmall)
        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
            placeholder = { Text(stringResource(Res.string.widget_picker_search), maxLines = 1, overflow = TextOverflow.Ellipsis) },
            leadingIcon = { Icon(FzIcons.Search, null) },
            trailingIcon = if (query.isEmpty()) null else ({ IconButton(onClick = { query = "" }) { Icon(FzIcons.X, null) } }),
            shape = MaterialTheme.shapes.large,
        )
        val all = entries
        when {
            all == null -> CircularProgressIndicator()
            all.isEmpty() -> Text(stringResource(if (hub().servers.value.isEmpty()) Res.string.widget_picker_sign_in else Res.string.widget_picker_none))
            else -> {
                val categories = WidgetCategory.entries.filter { c -> all.any { it.choice.category == c } }
                Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    FilterChip(selected = filter == null, onClick = { filter = null }, label = { Text(stringResource(Res.string.widget_filter_all)) })
                    categories.forEach { c -> FilterChip(selected = filter == c, onClick = { filter = if (filter == c) null else c }, label = { Text(stringResource(c.label())) }) }
                }
                val shown = all.filter { e -> (filter == null || e.choice.category == filter) && matches(query, e.choice.label, e.choice.sub, e.server) }
                if (shown.isEmpty()) Text(stringResource(Res.string.widget_picker_none), color = MaterialTheme.colorScheme.onSurfaceVariant)
                // The element of the widget placed comes first (the price card for the price widget).
                val ordered = shown.sortedBy { if (it.choice.config.element == preferred) 0 else 1 }
                val groups = WidgetGroup.entries.sortedBy { g -> if (ordered.any { it.choice.group == g && it.choice.config.element == preferred }) 0 else 1 }
                LazyColumn {
                    groups.forEach { g ->
                        val inGroup = ordered.filter { it.choice.group == g }
                        if (inGroup.isEmpty()) return@forEach
                        item(key = "h-$g", contentType = "header") {
                            Text(
                                stringResource(g.label()).uppercase(),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.padding(top = 12.dp, bottom = 4.dp, start = 4.dp),
                            )
                        }
                        items(inGroup, key = { "${it.choice.config.serverId}/${it.choice.key}" }, contentType = { "entry" }) { e -> ChoiceRow(e, query) { pick(e.choice.config) } }
                    }
                }
            }
        }
    }
}

@Composable
private fun ChoiceRow(e: Entry, query: String, onClick: () -> Unit) {
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 8.dp, horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        IconBadge(e.choice.icon.vector(), MaterialTheme.colorScheme.primary, size = 36.dp)
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(highlighted(e.choice.label, query), style = MaterialTheme.typography.bodyLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                listOfNotNull(e.choice.sub, e.server).joinToString(" · "),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
            )
        }
        Icon(FzIcons.ChevronRight, null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
