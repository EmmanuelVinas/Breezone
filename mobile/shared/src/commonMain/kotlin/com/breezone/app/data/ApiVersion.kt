package com.breezone.app.data

import com.breezone.app.APP_VERSION
import kotlinx.serialization.Serializable

/**
 * API version this app speaks, sent in [CLIENT_API_HEADER] with every request. Raise it with the
 * server's `API_VERSION` when the app starts relying on a breaking change (policy in docs/API.md).
 */
const val CLIENT_API = 1

/** Oldest server API this app still works with. */
const val MIN_SERVER_API = 1

const val CLIENT_API_HEADER = "Breezone-Api"

/** `GET /health`. Servers up to 0.4.x send no API version: they speak API 1. */
@Serializable
data class Health(
    val status: String = "",
    val version: String? = null,
    val apiVersion: Int = 1,
    val minClientApi: Int = 1,
    /** Oldest app version able to drive this server, in the app's own numbering (servers before 0.16 send none). */
    val minAppVersion: String? = null,
)

enum class UpdateNeeded { App, Server }

fun updateNeeded(health: Health, appVersion: String = APP_VERSION): UpdateNeeded? = when {
    health.apiVersion < MIN_SERVER_API -> UpdateNeeded.Server
    CLIENT_API < health.minClientApi -> UpdateNeeded.App
    health.minAppVersion?.let { olderThan(appVersion, it) } == true -> UpdateNeeded.App
    else -> null
}

/** `0.14.0-debug` < `0.15.0`: compares the numbers only; an unreadable version is never older. */
internal fun olderThan(version: String, min: String): Boolean {
    fun parts(v: String): List<Int>? = v.substringBefore('-').split('.').map { it.toIntOrNull() ?: return null }
    val a = parts(version) ?: return false
    val b = parts(min) ?: return false
    for (i in 0 until maxOf(a.size, b.size)) {
        val d = a.getOrElse(i) { 0 } - b.getOrElse(i) { 0 }
        if (d != 0) return d < 0
    }
    return false
}

/** The server speaks a newer API than the app: still compatible, but an app update would add features. */
fun appUpdateAvailable(health: Health) = health.apiVersion > CLIENT_API && updateNeeded(health) == null

class IncompatibleException(
    val update: UpdateNeeded,
    val serverVersion: String?,
    message: String,
    /** The app version this server asks for, when it tells. */
    val minAppVersion: String? = null,
) : Exception(message)
