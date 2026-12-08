package com.breezone.app.data

import com.breezone.app.ui.screens.sceneTrigger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class TimersTest {
    @Test
    fun aTimerTellsTheSceneItStarts() {
        val json = """[{"id":1,"label":"Lancer la scène « Je pars »","run_at":100,"target":{"kind":"scene","routine_id":7},"command":{},"created_by":"admin","created_at":1},
            {"id":2,"label":"Éteindre · Étage","run_at":200,"target":{"kind":"group","installation_id":3,"group":"Étage"},"command":{"on":false}}]"""
        val (scene, zones) = FzJson.decodeFromString<List<Timer>>(json)
        assertEquals(7L, scene.sceneId)
        assertNull(zones.sceneId)
        assertEquals(3L, zones.installationId)
    }

    @Test
    fun anAutomationStartingASceneAtATimeIsFound() {
        val json = """{"id":4,"name":"Je pars · en semaine à 07:30","enabled":true,
            "triggers":[{"kind":"time","time":"07:30","days":[1,2,3,4,5]}],"actions":[{"kind":"scene","routine_id":7}]}"""
        val rule = FzJson.decodeFromString<Automation>(json)
        assertNotNull(sceneTrigger(rule, 7))
        assertNull(sceneTrigger(rule, 8))
        assertNull(sceneTrigger(rule.copy(enabled = false), 7))
    }
}
