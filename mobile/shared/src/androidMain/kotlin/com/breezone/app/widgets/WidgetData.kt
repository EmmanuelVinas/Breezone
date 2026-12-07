package com.breezone.app.widgets

import android.content.Context
import com.breezone.app.data.BreezoneApi
import com.breezone.app.data.FzJson
import com.breezone.app.data.Hub
import org.koin.core.context.GlobalContext

/** The entries of the launcher's list of widgets; each opens the same choice, on its own filter. */
enum class WidgetKind(val element: WidgetElement, val category: WidgetCategory?) {
    Zone(WidgetElement.Zone, WidgetCategory.Climate),
    Energy(WidgetElement.EnergyNow, WidgetCategory.Energy),
    Price(WidgetElement.Price, WidgetCategory.Energy),
    Device(WidgetElement.Device, null),
    Scenes(WidgetElement.Scenes, WidgetCategory.Scenes),
}

/** The choices of the widgets, kept by widget id. */
object WidgetStore {
    private fun prefs(context: Context) = context.getSharedPreferences("breezone_widgets", Context.MODE_PRIVATE)

    fun get(context: Context, appWidgetId: Int): WidgetConfig? =
        prefs(context).getString("w$appWidgetId", null)?.let { runCatching { FzJson.decodeFromString(WidgetConfig.serializer(), it) }.getOrNull() }

    fun set(context: Context, appWidgetId: Int, config: WidgetConfig) {
        prefs(context).edit().putString("w$appWidgetId", FzJson.encodeToString(WidgetConfig.serializer(), config)).apply()
    }

    fun remove(context: Context, appWidgetId: Int) {
        prefs(context).edit().remove("w$appWidgetId").apply()
    }
}

/**
 * The hub of the app: the widgets go through its sessions (a refresh token is used once; a second
 * client of its own would sign the user out).
 */
internal fun hub(): Hub = GlobalContext.get().get()

internal fun api(serverId: String): BreezoneApi? = hub().api(serverId)
