package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class DevicesTest {
    @Test
    fun decodesModuleDevicesAndTheirStates() {
        val json = """[
            {"id":7,"kind":"light","traits":["light@1"],"source":"hue","source_id":2,"installation_id":null,"reference":"3",
             "name":"Plafonnier","room_id":1,"role":null,"measures":{"device_id":null,"room_id":null},"position":0,"available":true,
             "state":{"on":true,"brightness":70,"color_temp":2900,"color_temp_min":2000,"color_temp_max":6500,"mode":"white","reachable":true}},
            {"id":9,"kind":"shutter","traits":["cover.position@1"],"source":"homekit","source_id":3,"installation_id":null,"reference":"2.8",
             "name":"Baie","room_id":null,"position":1,"available":true,"state":{"position":40,"moving":"closing","target":0}},
            {"id":1,"kind":"climate.zone","traits":["climate.zone@1"],"source":"airzone","installation_id":1,
             "reference":{"system_id":1,"zone_id":2},"name":"Salon","room_id":null,"position":0,"available":true,"state":null}
        ]"""
        val devices = ServerDevices(FzJson.decodeFromString<List<DeviceView>>(json), loaded = true)
        assertEquals(listOf(7L, 9L), devices.modules.map { it.id }, "the Airzone zones are not modules")
        val light = devices.withTrait(TraitIds.LIGHT).single().stateAs(LightState.serializer())!!
        assertEquals(70L, light.brightness)
        assertEquals(LightMode.White, light.mode)
        val cover = devices.withTrait(TraitIds.COVER).single().stateAs(CoverPositionState.serializer())!!
        assertEquals(CoverPositionMoving.Closing, cover.moving)
        assertEquals(0L, cover.target)
    }

    @Test
    fun eachDeviceGoesWithItsInstallation() {
        val home = Installation(id = 1, name = "Maison", access = "local")
        val office = Installation(id = 2, name = "Bureau", access = "node", node = NodeRef(id = 7, name = "Bureau"))
        val all = listOf(home, office)
        val zone = DeviceView(id = 1, installationId = 2)
        val lamp = DeviceView(id = 2, sourceId = 3)
        val shared = DeviceView(id = 3, sourceId = 4, nodeId = 7)
        val orphan = DeviceView(id = 4, sourceId = 5, nodeId = 9)
        assertEquals(listOf(2L, 4L), listOf(zone, lamp, shared, orphan).filter { it.goesWith(home, all) }.map { it.id })
        assertEquals(listOf(1L, 3L), listOf(zone, lamp, shared, orphan).filter { it.goesWith(office, all) }.map { it.id })
        // A server reaching only other servers' installations shows its own modules with them.
        assertTrue(lamp.goesWith(office, listOf(office)))
    }

    @Test
    fun aDeviceTheUserMayNotDriveHasItsControlsOff() {
        val read = { json: String -> FzJson.decodeFromString(DeviceView.serializer(), json) }
        assertFalse(read("""{"id":1,"available":true,"can_control":false}""").usable)
        assertTrue(read("""{"id":1,"available":true,"can_control":true}""").usable)
        assertTrue(read("""{"id":1,"available":true}""").usable, "an older server decides")
        assertFalse(read("""{"id":1,"available":false,"can_control":true}""").usable)
    }
}
