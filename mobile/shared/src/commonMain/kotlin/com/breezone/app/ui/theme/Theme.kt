package com.breezone.app.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import com.breezone.app.data.AppTheme
import com.breezone.app.data.DarkMode
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Colors specific to Breezone (operation modes and states), same palette as the web UI. */
@Immutable
data class FzColors(
    val heat: Color,
    val cool: Color,
    val fan: Color,
    /** Ventilation (VMC): a pale sky blue. */
    val air: Color,
    val dry: Color,
    val success: Color,
    val warning: Color,
    val card: Color,
    val muted: Color,
    /** A light that is on. */
    val light: Color,
    /** Shutters and windows. */
    val shutter: Color,
)

private val DarkFz = FzColors(
    heat = Color(0xFFFF7643),
    cool = Color(0xFF5DB7EE),
    fan = Color(0xFFB395F0),
    air = Color(0xFF95D7E7),
    dry = Color(0xFF45D3B8),
    success = Color(0xFF48D08A),
    warning = Color(0xFFF2C14E),
    card = Color(0xFF151C2B),
    muted = Color(0xFF8A93A6),
    light = Color(0xFFF5D68A),
    shutter = Color(0xFFA9BEDF),
)

private val LightFz = FzColors(
    heat = Color(0xFFE84C1D),
    cool = Color(0xFF2F86C9),
    fan = Color(0xFF8A5FD6),
    air = Color(0xFF3C8CA3),
    dry = Color(0xFF1E9C86),
    success = Color(0xFF1F9D5C),
    warning = Color(0xFFC98A0E),
    card = Color(0xFFFFFFFF),
    muted = Color(0xFF6B7385),
    light = Color(0xFFC9971E),
    shutter = Color(0xFF5F7DA8),
)

private val DarkScheme = darkColorScheme(
    primary = Color(0xFF40D0D8),
    onPrimary = Color(0xFF07262B),
    secondary = Color(0xFF26304A),
    onSecondary = Color(0xFFF2F4F8),
    // Selected chips and segments: the accent, as on the web.
    secondaryContainer = Color(0xFF15434A),
    onSecondaryContainer = Color(0xFF9BEFF3),
    background = Color(0xFF0B1220),
    onBackground = Color(0xFFF2F4F8),
    surface = Color(0xFF0B1220),
    onSurface = Color(0xFFF2F4F8),
    surfaceVariant = Color(0xFF1C2435),
    onSurfaceVariant = Color(0xFF9AA3B5),
    surfaceContainer = Color(0xFF151C2B),
    surfaceContainerHigh = Color(0xFF1C2435),
    surfaceContainerLow = Color(0xFF111827),
    outline = Color(0x33FFFFFF),
    outlineVariant = Color(0x1AFFFFFF),
    error = Color(0xFFF2665A),
)

private val LightScheme = lightColorScheme(
    primary = Color(0xFF0F8F98),
    onPrimary = Color.White,
    secondaryContainer = Color(0xFFCDEFF1),
    onSecondaryContainer = Color(0xFF06454A),
    background = Color(0xFFF6F8FB),
    surface = Color(0xFFF6F8FB),
    surfaceVariant = Color(0xFFE9EDF3),
    surfaceContainer = Color.White,
    surfaceContainerHigh = Color(0xFFEFF2F7),
    surfaceContainerLow = Color(0xFFF1F4F8),
    onSurfaceVariant = Color(0xFF5B6476),
    outline = Color(0xFFD5DBE5),
    outlineVariant = Color(0xFFE3E8EF),
)

val LocalFzColors = staticCompositionLocalOf { DarkFz }

/** The colours of the widgets of the phone's home screen: (light, dark) pairs. */
object WidgetPalette {
    val background = LightFz.card to DarkFz.card
    val text = LightScheme.onSurface to DarkScheme.onSurface
    val muted = LightFz.muted to DarkFz.muted
    val primary = LightScheme.primary to DarkScheme.primary
    val onPrimary = LightScheme.onPrimary to DarkScheme.onPrimary
    val button = LightScheme.surfaceVariant to DarkScheme.surfaceVariant
    val solar = LightFz.warning to DarkFz.warning
    val export = LightFz.success to DarkFz.success
    val heat = LightFz.heat to DarkFz.heat
    val cool = LightFz.cool to DarkFz.cool
    val bad = LightScheme.error to DarkScheme.error
}

object FzShapes {
    /** Text fields, large buttons and framed blocks of forms. */
    val field = RoundedCornerShape(16.dp)

    val button = RoundedCornerShape(14.dp)
}

object Fz {
    val colors: FzColors @Composable get() = LocalFzColors.current
    val shapes = FzShapes
}

private val FzTypography = Typography().let { t ->
    t.copy(
        displayLarge = t.displayLarge.copy(fontWeight = FontWeight.SemiBold, letterSpacing = (-1.5).sp),
        displayMedium = t.displayMedium.copy(fontWeight = FontWeight.SemiBold, letterSpacing = (-1).sp),
        headlineMedium = t.headlineMedium.copy(fontWeight = FontWeight.SemiBold, letterSpacing = (-0.5).sp),
        titleLarge = t.titleLarge.copy(fontWeight = FontWeight.SemiBold),
        titleMedium = t.titleMedium.copy(fontWeight = FontWeight.SemiBold),
    )
}

/** Classic: very bold, tight headings, as on the brand visuals. */
private val ClassicTypography = FzTypography.let { t ->
    t.copy(
        displayLarge = t.displayLarge.copy(fontWeight = FontWeight.ExtraBold),
        displayMedium = t.displayMedium.copy(fontWeight = FontWeight.ExtraBold),
        headlineMedium = t.headlineMedium.copy(fontWeight = FontWeight.ExtraBold, letterSpacing = (-0.8).sp),
        titleLarge = t.titleLarge.copy(fontWeight = FontWeight.Bold),
    )
}

/** Aurora: serif headings. */
private val AuroraTypography = FzTypography.let { t ->
    t.copy(
        displayLarge = t.displayLarge.copy(fontFamily = FontFamily.Serif),
        displayMedium = t.displayMedium.copy(fontFamily = FontFamily.Serif),
        headlineMedium = t.headlineMedium.copy(fontFamily = FontFamily.Serif, letterSpacing = 0.sp),
        titleLarge = t.titleLarge.copy(fontFamily = FontFamily.Serif),
    )
}

/** What a theme changes: the neutrals and the accent. Heating, cooling and the states keep their colours. */
private data class Neutrals(
    val background: Color,
    val card: Color,
    val high: Color,
    val low: Color,
    val variant: Color,
    val text: Color,
    val muted: Color,
    val outline: Color,
    val outlineVariant: Color,
    val primary: Color,
    val onPrimary: Color,
    val selected: Color,
    val onSelected: Color,
)

private fun ColorScheme.with(n: Neutrals) = copy(
    primary = n.primary,
    onPrimary = n.onPrimary,
    secondaryContainer = n.selected,
    onSecondaryContainer = n.onSelected,
    background = n.background,
    onBackground = n.text,
    surface = n.background,
    onSurface = n.text,
    surfaceVariant = n.variant,
    onSurfaceVariant = n.muted,
    surfaceContainer = n.card,
    surfaceContainerHigh = n.high,
    surfaceContainerLow = n.low,
    outline = n.outline,
    outlineVariant = n.outlineVariant,
)

private fun FzColors.with(n: Neutrals) = copy(card = n.card, muted = n.muted)

/** The neutrals of each theme (web/src/palettes.css), at night then by day; none for the original one. */
private val THEMES: Map<AppTheme, Pair<Neutrals, Neutrals>> = mapOf(
    AppTheme.Classic to (
        Neutrals(Color(0xFF0D1636), Color(0xFF16224C), Color(0xFF1C2A5A), Color(0xFF111C42), Color(0xFF1C2A5A), Color(0xFFEEF1FB), Color(0xFFA9B3D6), Color(0x33FFFFFF), Color(0x1AFFFFFF), Color(0xFF5FD0C3), Color(0xFF0D1636), Color(0xFF1B4A57), Color(0xFFA6EFE6)) to
            Neutrals(Color(0xFFF4F6FC), Color.White, Color(0xFFE9EDF8), Color(0xFFEEF1F9), Color(0xFFE3E8F5), Color(0xFF0D1636), Color(0xFF5A6488), Color(0xFFD6DCEC), Color(0xFFE1E6F3), Color(0xFF0F7F78), Color.White, Color(0xFFCDEFEA), Color(0xFF064540))
        ),
    AppTheme.Breezone to (
        Neutrals(Color(0xFF0E1320), Color(0xFF161C2B), Color(0xFF1E2536), Color(0xFF121827), Color(0xFF1E2536), Color(0xFFF1F4F9), Color(0xFF9AA3B5), Color(0x33FFFFFF), Color(0x1AFFFFFF), Color(0xFF40D0D8), Color(0xFF07262B), Color(0xFF15434A), Color(0xFF9BEFF3)) to
            Neutrals(Color(0xFFEEF2F7), Color.White, Color(0xFFE6EBF2), Color(0xFFE9EEF4), Color(0xFFE1E7EF), Color(0xFF141A2A), Color(0xFF5F6779), Color(0xFFD3DAE5), Color(0xFFDDE3EC), Color(0xFF0B7C8C), Color.White, Color(0xFFCDEBEF), Color(0xFF06454A))
        ),
    AppTheme.Aurora to (
        Neutrals(Color(0xFF17120F), Color(0xFF221B16), Color(0xFF2C231C), Color(0xFF1C1612), Color(0xFF2C231C), Color(0xFFF6EFE7), Color(0xFFB8A999), Color(0x33FFEBD7), Color(0x1AFFEBD7), Color(0xFFF08A6C), Color(0xFF2A150C), Color(0xFF4A2A1F), Color(0xFFFFD2C2)) to
            Neutrals(Color(0xFFFBF7F2), Color.White, Color(0xFFF3ECE3), Color(0xFFF6F0E8), Color(0xFFEFE7DD), Color(0xFF2A1F17), Color(0xFF76655A), Color(0xFFE3D8CB), Color(0xFFECE3D8), Color(0xFFB8482C), Color.White, Color(0xFFF6DCD2), Color(0xFF5A1F10))
        ),
    AppTheme.Graphite to (
        Neutrals(Color(0xFF0B0C0E), Color(0xFF15171A), Color(0xFF1F2125), Color(0xFF101114), Color(0xFF1F2125), Color(0xFFEDEDEE), Color(0xFF9A9CA3), Color(0x33FFFFFF), Color(0x1AFFFFFF), Color(0xFF7AA2F7), Color(0xFF0B0C0E), Color(0xFF1F2C48), Color(0xFFC5D6FB)) to
            Neutrals(Color(0xFFF6F6F7), Color.White, Color(0xFFECECEF), Color(0xFFF0F0F2), Color(0xFFE4E4E7), Color(0xFF18181B), Color(0xFF62646B), Color(0xFFD9D9DE), Color(0xFFE4E4E7), Color(0xFF3B6FD9), Color.White, Color(0xFFDCE6FB), Color(0xFF142F66))
        ),
)

/** The colours of a theme for its tile in the settings: background, card, accent, text. */
fun themePreview(theme: AppTheme, dark: Boolean): List<Color> {
    val n = THEMES[theme]?.let { if (dark) it.first else it.second }
    return if (n != null) {
        listOf(n.background, n.card, n.primary, n.text)
    } else {
        val s = if (dark) DarkScheme else LightScheme
        listOf(s.background, s.surfaceContainer, s.primary, s.onSurface)
    }
}

val TempStyle = TextStyle(fontFeatureSettings = "tnum", fontWeight = FontWeight.SemiBold)

@Composable
fun BreezoneTheme(theme: AppTheme = AppTheme.Original, dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    val neutrals = THEMES[theme]?.let { if (dark) it.first else it.second }
    val baseScheme = if (dark) DarkScheme else LightScheme
    val baseFz = if (dark) DarkFz else LightFz
    CompositionLocalProvider(LocalFzColors provides (neutrals?.let(baseFz::with) ?: baseFz)) {
        MaterialTheme(
            colorScheme = neutrals?.let(baseScheme::with) ?: baseScheme,
            typography = when (theme) {
                AppTheme.Classic -> ClassicTypography
                AppTheme.Aurora -> AuroraTypography
                else -> FzTypography
            },
            shapes = Shapes(
                small = RoundedCornerShape(12.dp),
                medium = RoundedCornerShape(18.dp),
                large = RoundedCornerShape(26.dp),
            ),
            content = content,
        )
    }
}

/** Whether the app shows its night colours in this mode. */
@Composable
fun DarkMode.isDark(): Boolean = when (this) {
    DarkMode.Dark -> true
    DarkMode.Light -> false
    DarkMode.System -> isSystemInDarkTheme()
}
