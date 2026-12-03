package com.breezone.app.data

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlin.math.abs
import kotlin.math.max
import kotlin.time.TimeSource

/**
 * What a command asked of a device, kept over the readings that still give the old state: some
 * hardware (lights above all) reports its new state seconds after it took the command. Without it,
 * a switch goes back and then over again.
 */
class ExpectedStates(private val now: () -> Long = monotonic(), private val holdMs: Long = HOLD_MS) {
    private data class Expected(val fields: JsonObject, val until: Long)

    private val expected = mutableMapOf<String, Expected>()

    fun expect(key: String, fields: JsonObject) {
        val held = fields.filterKeys { it in HELD }
        if (held.isEmpty()) return
        val before = expected[key]?.takeIf { now() < it.until }?.fields.orEmpty()
        expected[key] = Expected(JsonObject(before + held), now() + holdMs)
    }

    fun forget(key: String) {
        expected.remove(key)
    }

    /** The state to show: the one read, with what was asked as long as the device has not said it yet. */
    fun view(key: String, state: JsonObject?): JsonObject? {
        val e = expected[key] ?: return state
        val read = state ?: JsonObject(emptyMap())
        if (now() >= e.until || e.fields.all { (k, v) -> same(read[k], v) }) {
            expected.remove(key)
            return state
        }
        return JsonObject(read + e.fields)
    }

    companion object {
        const val HOLD_MS = 20_000L

        /** Fields a device settles on; a shutter's move or a charge is followed by other means. */
        private val HELD = setOf("on", "brightness", "color_temp", "color", "mode", "profile")

        private fun same(read: JsonElement?, asked: JsonElement): Boolean {
            val r = read as? JsonPrimitive ?: return false
            val a = asked as? JsonPrimitive ?: return false
            r.booleanOrNull?.let { return it == a.booleanOrNull }
            val rn = r.doubleOrNull
            val an = a.doubleOrNull
            // The hardware rounds on its own scale (a brightness out of 254, mireds).
            if (rn != null && an != null) return abs(rn - an) <= max(1.0, abs(an) * 0.02)
            return r.content.equals(a.content, ignoreCase = true)
        }

        private fun monotonic(): () -> Long {
            val start = TimeSource.Monotonic.markNow()
            return { start.elapsedNow().inWholeMilliseconds }
        }
    }
}
