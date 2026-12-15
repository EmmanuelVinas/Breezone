package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.breezone.app.data.AppTheme
import com.breezone.app.data.Appearance
import com.breezone.app.data.DarkMode
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.themePreview
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource

private val AppTheme.label: StringResource
    get() = when (this) {
        AppTheme.Original -> Res.string.appearance_theme_original
        AppTheme.Classic -> Res.string.appearance_theme_classic
        AppTheme.Breezone -> Res.string.appearance_theme_breezone
        AppTheme.Aurora -> Res.string.appearance_theme_aurora
        AppTheme.Graphite -> Res.string.appearance_theme_graphite
    }

/** The theme and mode of the app, kept on this phone (the web UI has its own, in the profile). */
@Composable
internal fun AppearanceCard(appearance: Appearance) {
    val theme by appearance.theme.collectAsState()
    val mode by appearance.mode.collectAsState()
    SectionCard {
        SectionTitle(stringResource(Res.string.appearance_title), FzIcons.Palette)
        Muted(stringResource(Res.string.appearance_hint))
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            AppTheme.entries.forEach { t -> ThemeTile(t, selected = t == theme) { appearance.setTheme(t) } }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            DarkMode.entries.forEach { m ->
                FilterChip(
                    selected = m == mode,
                    onClick = { appearance.setMode(m) },
                    label = {
                        Text(
                            stringResource(
                                when (m) {
                                    DarkMode.System -> Res.string.appearance_mode_system
                                    DarkMode.Dark -> Res.string.appearance_mode_dark
                                    DarkMode.Light -> Res.string.appearance_mode_light
                                }
                            )
                        )
                    },
                    leadingIcon = {
                        when (m) {
                            DarkMode.Dark -> Icon(FzIcons.Moon, null, Modifier.size(16.dp))
                            DarkMode.Light -> Icon(FzIcons.Sun, null, Modifier.size(16.dp))
                            DarkMode.System -> {}
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun ThemeTile(theme: AppTheme, selected: Boolean, onClick: () -> Unit) {
    val shape = RoundedCornerShape(16.dp)
    val border = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant
    Column(
        Modifier
            .width(104.dp)
            .clip(shape)
            .border(if (selected) 2.dp else 1.dp, border, shape)
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick),
    ) {
        Row(Modifier.fillMaxWidth().height(56.dp)) {
            Swatch(themePreview(theme, dark = true))
            Swatch(themePreview(theme, dark = false))
        }
        Row(Modifier.padding(horizontal = 10.dp, vertical = 8.dp)) {
            Text(
                stringResource(theme.label),
                style = MaterialTheme.typography.labelLarge,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                modifier = Modifier.weight(1f),
                maxLines = 1,
            )
            if (selected) Icon(FzIcons.Check, null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.primary)
        }
    }
}

/** Half a tile: the background, a card with its accent bar and a line of text. */
@Composable
private fun RowScope.Swatch(colors: List<Color>) {
    val (bg, card, accent, text) = colors
    Box(Modifier.weight(1f).fillMaxHeight().background(bg).padding(6.dp)) {
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(6.dp)).background(card).padding(5.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Box(Modifier.fillMaxWidth(0.8f).height(5.dp).clip(RoundedCornerShape(3.dp)).background(accent))
            Box(Modifier.fillMaxWidth(0.5f).height(3.dp).clip(RoundedCornerShape(2.dp)).background(text.copy(alpha = 0.4f)))
        }
    }
}
