package com.breezone.app.ui

import com.breezone.app.ui.home.MeshLink
import com.breezone.app.ui.home.MeshNode
import com.breezone.app.ui.home.meshTree
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class MeshTreeTest {
    private fun node(id: String, role: String = "end") = MeshNode(id, id, role, "thread", true)

    @Test
    fun eachNodeHangsUnderItsStrongestLinkAndTheUnreachedComeLast() {
        val nodes = listOf(node("a"), node("hub", "hub"), node("r", "router"), node("lost"))
        val links = listOf(
            MeshLink("hub", "a", "weak"),
            MeshLink("r", "a", "strong"),
            MeshLink("hub", "r", "medium"),
        )
        val tree = meshTree(nodes, links)
        assertEquals(listOf("hub" to 0, "r" to 1, "a" to 1, "lost" to -1), tree.map { it.node.id to it.depth })
        // "a" is reached from the hub in one hop, even though its link to the relay is stronger.
        assertEquals("hub", tree.first { it.node.id == "a" }.parent)
        assertNull(tree.last().parent)
    }
}
