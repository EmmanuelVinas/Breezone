package com.breezone.app.widgets

import com.breezone.app.data.BreezoneApi
import com.breezone.app.data.DEMO_URL
import com.breezone.app.data.ServerAccount
import com.breezone.app.data.demoHttpClient
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** The widgets read from the demo server of the app, which answers like a real one. */
class WidgetModelTest {
    private fun demo() = BreezoneApi(demoHttpClient(), ServerAccount("demo", DEMO_URL, "Démo", "demo", refreshToken = "demo")) {}

    @Test
    fun everyChoiceShowsSomething() = runTest {
        val api = demo()
        val choices = widgetChoices(api, "demo")
        assertTrue(choices.isNotEmpty())
        // One of each element the demo home has.
        val elements = choices.map { it.config.element }.toSet()
        assertTrue(WidgetElement.Device in elements && WidgetElement.Price in elements && WidgetElement.Scene in elements, "$elements")
        assertEquals(choices.size, choices.map { it.key }.toSet().size, "keys are unique")
        choices.forEach { c -> assertNotNull(loadWidget(api, c.config), "${c.key} ${c.label}") }
    }

    @Test
    fun aShutterHasItsThreeButtonsAndOneForTheSmallestSize() = runTest {
        val api = demo()
        val shutter = widgetChoices(api, "demo").first { it.icon == WidgetIcon.Shutter && it.group == WidgetGroup.Devices }
        val view = loadWidget(api, shutter.config)!!
        assertNotNull(view.closed)
        assertTrue(view.buttons.map { it.kind }.containsAll(listOf(WidgetButtonKind.Up, WidgetButtonKind.Down)))
        assertTrue(view.main?.kind == WidgetButtonKind.Up || view.main?.kind == WidgetButtonKind.Down)
    }

    @Test
    fun theButtonOfAShutterMovesIt() = runTest {
        val api = demo()
        val shutter = widgetChoices(api, "demo").first { it.icon == WidgetIcon.Shutter && it.group == WidgetGroup.Devices }
        val before = loadWidget(api, shutter.config)!!
        before.main!!.command.run(api, shutter.config)
        val after = loadWidget(api, shutter.config)!!
        assertTrue(after.closed != before.closed || after.sub != before.sub, "${before.sub} → ${after.sub}")
    }

    @Test
    fun thePriceGivesTheTempoColorsWhenKnown() = runTest {
        val api = demo()
        val price = widgetChoices(api, "demo").first { it.config.element == WidgetElement.Price }
        val view = loadWidget(api, price.config)!!
        assertTrue(view.value != null)
        assertEquals(view.dots.isNotEmpty(), view.dotsText != null)
    }

    @Test
    fun aWidgetOfTheFirstVersionsKeepsWhatItShowed() {
        val lights = WidgetConfig("s", roomId = 3).resolved(WidgetElement.Device)
        assertEquals(WidgetElement.Lights, lights.element)
        val device = WidgetConfig("s", deviceId = 5).resolved(WidgetElement.Device)
        assertEquals(WidgetElement.Device, device.element)
        val chosen = WidgetConfig("s", WidgetElement.Scene, routineId = 1).resolved(WidgetElement.Zone)
        assertEquals(WidgetElement.Scene, chosen.element)
    }
}
