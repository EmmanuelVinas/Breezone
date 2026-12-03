package com.breezone.app.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals

class ExpectedStatesTest {
    private var t = 0L
    private val expected = ExpectedStates({ t })
    private val off = buildJsonObject { put("on", false); put("brightness", 40) }

    @Test
    fun aLightTurnedOffStaysOffUntilItSaysSoThenTheReadingsWin() {
        val lit = buildJsonObject { put("on", true); put("brightness", 40) }
        expected.expect("s/1", buildJsonObject { put("on", false) })
        // The answer and the next readings still say it is lit: no going back.
        t = 6_000
        assertEquals(JsonPrimitive(false), expected.view("s/1", lit)?.get("on"))
        // It said it: what it reads is shown again, even when lit by hand afterwards.
        assertEquals(off, expected.view("s/1", off))
        assertEquals(lit, expected.view("s/1", lit))
    }

    @Test
    fun theHardwareWinsWhenSilentTooLong() {
        val lit = buildJsonObject { put("on", true) }
        expected.expect("s/1", buildJsonObject { put("on", false) })
        t = ExpectedStates.HOLD_MS
        assertEquals(lit, expected.view("s/1", lit))
    }

    @Test
    fun aBrightnessRoundedByTheHardwareIsTheOneAsked() {
        expected.expect("s/1", buildJsonObject { put("brightness", 100) })
        val rounded = buildJsonObject { put("on", true); put("brightness", 99) }
        assertEquals(rounded, expected.view("s/1", rounded))
    }

    @Test
    fun aShutterMoveIsNotHeld() {
        expected.expect("s/2", buildJsonObject { put("target", 40); put("moving", "opening") })
        val atRest = buildJsonObject { put("position", 20) }
        assertEquals(atRest, expected.view("s/2", atRest))
    }

    @Test
    fun aRefusedCommandIsForgotten() {
        expected.expect("s/1", buildJsonObject { put("on", false) })
        expected.forget("s/1")
        val lit = JsonObject(mapOf("on" to JsonPrimitive(true)))
        assertEquals(lit, expected.view("s/1", lit))
    }
}
