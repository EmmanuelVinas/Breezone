package com.breezone.app.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** Where the reports go: Firebase (Crashlytics and Analytics) on both platforms. */
interface TelemetrySink {
    /** Starts the service with each kind of report switched on or off. */
    fun start(crashReports: Boolean, usage: Boolean)

    fun setCrashReports(on: Boolean)

    fun setUsage(on: Boolean)

    fun screen(name: String, properties: Map<String, String>)
}

/**
 * Crash reports and anonymous usage statistics, sent by store builds only.
 *
 * Crash reports are on by default (needed to fix the app), usage statistics only once the user
 * accepted them; both can be switched off in the settings. Nothing identifies the user: no account,
 * no server address, no names of devices or rooms, no advertising identifier.
 */
class Telemetry(private val store: SecureStore) {
    private val _crashReports = MutableStateFlow(store.get(CRASHES_KEY) != "off")
    private val _usage = MutableStateFlow(store.get(USAGE_KEY)?.let { it == "on" })
    private var sink: TelemetrySink? = null

    /** Crash reports are sent (default: yes). */
    val crashReports: StateFlow<Boolean> = _crashReports.asStateFlow()

    /** Usage statistics: accepted, refused, or `null` while the user has not answered. */
    val usage: StateFlow<Boolean?> = _usage.asStateFlow()

    /** Whether this build sends anything: false for debug and test builds, and without a Firebase configuration. */
    val active: Boolean get() = sink != null

    fun start(sink: TelemetrySink, enabled: Boolean) {
        if (!enabled || active) return
        this.sink = sink
        sink.start(_crashReports.value, _usage.value == true)
    }

    fun setCrashReports(on: Boolean) {
        _crashReports.value = on
        store.set(CRASHES_KEY, if (on) "on" else "off")
        sink?.setCrashReports(on)
    }

    fun setUsage(on: Boolean) {
        _usage.value = on
        store.set(USAGE_KEY, if (on) "on" else "off")
        sink?.setUsage(on)
    }

    /** A screen of the app, named after its navigation route (`HouseRoute` → `House`). */
    fun screen(name: String, properties: Map<String, String> = emptyMap()) {
        if (_usage.value == true) sink?.screen(name, properties)
    }

    private companion object {
        const val CRASHES_KEY = "telemetry.crashes"
        const val USAGE_KEY = "telemetry.usage"
    }
}
