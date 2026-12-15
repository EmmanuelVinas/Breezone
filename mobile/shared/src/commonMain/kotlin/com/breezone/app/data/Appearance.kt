package com.breezone.app.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** The themes of the app, the same as those of the web UI. */
enum class AppTheme(val id: String) {
    Original("original"),
    Classic("classic"),
    Breezone("breezone"),
    Aurora("aurora"),
    Graphite("graphite"),
}

/** Night, day, or as the phone. */
enum class DarkMode(val id: String) {
    System("system"),
    Dark("dark"),
    Light("light"),
}

/**
 * The theme and mode of the app, kept on the phone: the app may be linked to several servers,
 * with a different account on each, and the web UI keeps its own choice in the profile.
 */
class Appearance(private val store: SecureStore) {
    private val _theme = MutableStateFlow(AppTheme.entries.firstOrNull { it.id == store.get(THEME_KEY) } ?: AppTheme.Original)
    private val _mode = MutableStateFlow(DarkMode.entries.firstOrNull { it.id == store.get(MODE_KEY) } ?: DarkMode.System)

    val theme: StateFlow<AppTheme> = _theme.asStateFlow()
    val mode: StateFlow<DarkMode> = _mode.asStateFlow()

    fun setTheme(theme: AppTheme) {
        _theme.value = theme
        store.set(THEME_KEY, theme.id)
    }

    fun setMode(mode: DarkMode) {
        _mode.value = mode
        store.set(MODE_KEY, mode.id)
    }

    private companion object {
        const val THEME_KEY = "appearance.theme"
        const val MODE_KEY = "appearance.mode"
    }
}
