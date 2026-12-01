package com.breezone.app.data

import com.breezone.app.POSTHOG_HOST
import com.breezone.app.POSTHOG_TOKEN
import com.posthog.kmp.PersonProfiles
import com.posthog.kmp.PostHog
import com.posthog.kmp.PostHogBeforeSend
import com.posthog.kmp.PostHogConfig
import com.posthog.kmp.PostHogContext
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Crash reports and anonymous usage statistics, sent to PostHog (EU cloud) by store builds only.
 *
 * Crash reports are on by default (needed to fix the app), usage statistics only once the user
 * accepted them; both can be switched off in the settings. Nothing identifies the user: no person
 * profile, no server address, no names of devices or rooms.
 */
class Telemetry(private val store: SecureStore) {
    private val _crashReports = MutableStateFlow(store.get(CRASHES_KEY) != "off")
    private val _usage = MutableStateFlow(store.get(USAGE_KEY)?.let { it == "on" })

    /** Crash reports are sent (default: yes). */
    val crashReports: StateFlow<Boolean> = _crashReports.asStateFlow()

    /** Usage statistics: accepted, refused, or `null` while the user has not answered. */
    val usage: StateFlow<Boolean?> = _usage.asStateFlow()

    /** Whether this build sends anything: false for debug and test builds. */
    var active: Boolean = false
        private set

    fun start(context: PostHogContext, enabled: Boolean) {
        if (!enabled || POSTHOG_TOKEN.isBlank()) return
        active = true
        PostHog.setup(
            PostHogConfig(POSTHOG_TOKEN) {
                host = POSTHOG_HOST
                personProfiles = PersonProfiles.NEVER
                // Screens are named from the navigation routes (see `screen`), never from activities.
                captureScreenViews = false
                // A deep link carries the address of a server.
                captureDeepLinks = false
                capturePushNotificationSubscriptions = false
                capturePushNotificationOpened = false
                preloadFeatureFlags = false
                sendFeatureFlagEvent = false
                surveys = false
                errorTracking {
                    autoCapture = true
                    inAppIncludes = listOf("com.breezone")
                }
                beforeSend = listOf(PostHogBeforeSend { event ->
                    val crash = event.event == EXCEPTION_EVENT
                    if ((crash && _crashReports.value) || (!crash && _usage.value == true)) event else null
                })
            },
            context,
        )
    }

    fun setCrashReports(on: Boolean) {
        _crashReports.value = on
        store.set(CRASHES_KEY, if (on) "on" else "off")
    }

    fun setUsage(on: Boolean) {
        _usage.value = on
        store.set(USAGE_KEY, if (on) "on" else "off")
    }

    /** A screen of the app, named after its navigation route (`HouseRoute` → `House`). */
    fun screen(name: String, properties: Map<String, Any?>? = null) {
        if (active && _usage.value == true) PostHog.screen(name, properties)
    }

    private companion object {
        const val CRASHES_KEY = "telemetry.crashes"
        const val USAGE_KEY = "telemetry.usage"
        const val EXCEPTION_EVENT = "\$exception"
    }
}
