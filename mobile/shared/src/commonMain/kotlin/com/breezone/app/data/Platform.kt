package com.breezone.app.data

/**
 * Small key/value store backed by the platform secure storage:
 * Android Keystore (AES-GCM) / iOS Keychain. Values are lost (→ the user is asked for the
 * password again) only if that secure storage is reset, e.g. on a new device.
 */
expect class SecureStore {
    fun get(key: String): String?
    fun set(key: String, value: String)
    fun remove(key: String)
}

/** Human readable name of this device, shown in the server's "connected devices" list. */
expect fun deviceName(): String

/** The page of this app in the platform's store, to update it when a server asks for it: the store app's own link first, then the web page. */
expect val STORE_URLS: List<String>

/**
 * The system blocks this app from the local network (Android 17+ "local network" permission
 * refused). Used to explain a connection failure instead of showing a timeout.
 */
expect fun localNetworkBlocked(): Boolean

/** Writes a failure to the system log (logcat, the iOS console), for whom debugs the app. */
expect fun logError(what: String, error: Throwable)

/** The app's cache directory (files the system may delete when short of space), or null. */
expect fun cacheDirectory(): String?

/**
 * The phone's language ("fr", "en"…), outside composables: the API calls and the texts built
 * outside a screen. Composables read `LocalLocale` instead.
 */
@Suppress("DEPRECATION") // No replacement outside a composition; the app restarts when the language changes.
fun phoneLanguage(): String = androidx.compose.ui.text.intl.Locale.current.language
