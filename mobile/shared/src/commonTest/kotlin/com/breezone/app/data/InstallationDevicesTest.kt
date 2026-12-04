package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A server with its own house (Hue lights, scenes, rooms, a module page) and an office another server shares. */
class InstallationDevicesTest {
    private val home = Installation(id = 1, name = "Maison", access = "local")
    private val office = Installation(id = 2, name = "Bureau", access = "node", node = NodeRef(id = 7, name = "Bureau"))
    private val servers = listOf(ServerState(ServerAccount("s", "http://192.168.1.2", "Serveur", "admin"), installations = listOf(home, office), loaded = true))

    private val homeZone = DeviceView(id = 1, installationId = 1, traits = listOf("climate.zone@1"))
    private val officeZone = DeviceView(id = 2, installationId = 2, traits = listOf("climate.zone@1"))
    private val homeLamp = DeviceView(id = 3, sourceId = 10, traits = listOf(TraitIds.LIGHT), roomId = 100)
    private val homeShutter = DeviceView(id = 4, sourceId = 11, traits = listOf(TraitIds.COVER), roomId = 100)
    private val officeLamp = DeviceView(id = 5, sourceId = 20, nodeId = 7, traits = listOf(TraitIds.LIGHT), roomId = 200)
    private val homeCamera = DeviceView(id = 6, sourceId = 12, traits = listOf(TraitIds.CAMERA))

    private val all = mapOf(
        "s" to ServerDevices(
            devices = listOf(homeZone, officeZone, homeLamp, homeShutter, officeLamp, homeCamera),
            rooms = listOf(Room(100, "Salon"), Room(200, "Open space"), Room(300, "Cave")),
            scenes = listOf(
                SceneView(10, "aurora", "Aurore boréale", deviceIds = listOf(3)),
                SceneView(10, "hills", "Collines vallonnées"),
                SceneView(20, "focus", "Concentration", deviceIds = listOf(5)),
            ),
            pages = listOf(UiPage(module = "hue", id = "ambiance")),
            loaded = true,
        ),
    )

    @Test
    fun theOfficeShowsNothingOfTheHouse() {
        val shown = servers.devicesOf(all, "s", office.id)
        assertEquals(listOf(2L, 5L), shown.devices.map { it.id })
        assertEquals(listOf(5L), shown.withTrait(TraitIds.LIGHT).map { it.id }, "the lights counted by the Lights screen")
        assertEquals(listOf("focus"), shown.scenes.map { it.id }, "the house's scenes are not offered")
        assertEquals(listOf(200L), shown.rooms.map { it.id })
        assertTrue(shown.pages.isEmpty(), "the house's module pages are not in the bar")
        assertTrue(shown.withTrait(TraitIds.CAMERA).isEmpty())
        assertTrue(shown.withTrait(TraitIds.COVER).isEmpty())
    }

    @Test
    fun theHouseShowsNothingOfTheOffice() {
        val shown = servers.devicesOf(all, "s", home.id)
        assertEquals(listOf(1L, 3L, 4L, 6L), shown.devices.map { it.id })
        assertEquals(listOf("aurora", "hills"), shown.scenes.map { it.id })
        assertEquals(listOf(100L, 300L), shown.rooms.map { it.id }, "its rooms and the empty ones, not the office's")
        assertEquals(1, shown.pages.size)
    }

    @Test
    fun anInstallationNotLoadedYetShowsNothing() {
        val loading = listOf(servers.single().copy(installations = emptyList(), loaded = false))
        val shown = loading.devicesOf(all, "s", office.id)
        assertTrue(shown.devices.isEmpty() && shown.scenes.isEmpty() && shown.pages.isEmpty() && shown.rooms.isEmpty())
    }

    @Test
    fun anotherServerShowsOnlyItsOwnDevices() {
        val other = ServerState(ServerAccount("o", "http://192.168.1.3", "Autre", "admin"), installations = listOf(Installation(id = 1, name = "Atelier")), loaded = true)
        val shown = (servers + other).devicesOf(all + ("o" to ServerDevices(loaded = true)), "o", 1)
        assertTrue(shown.devices.isEmpty() && shown.scenes.isEmpty() && shown.pages.isEmpty())
    }

    @Test
    fun withoutAnInstallationEverythingOfTheServerShows() {
        assertEquals(all.getValue("s"), servers.devicesOf(all, "s", null))
    }
}
