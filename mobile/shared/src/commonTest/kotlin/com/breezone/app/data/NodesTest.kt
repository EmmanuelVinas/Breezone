package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** The linked servers and their certificate, as `/api/nodes` and its `certificate` give them. */
class NodesTest {
    @Test
    fun readsALinkedServerWhoseCertificateChanged() {
        val nodes = FzJson.decodeFromString(
            kotlinx.serialization.builtins.ListSerializer(LinkedNode.serializer()),
            """[{"id": 3, "name": "Atelier", "url": "https://atelier.example:8428", "created_at": 1,
               "status": {"state": "certificate", "last_seen": 1797010925, "last_error": "HTTPS certificate different", "latency_ms": null, "permission": "control"},
               "installations": [{"id": 5, "name": "Atelier"}], "certificate_pinned": true, "offered": [], "peer": null}]""",
        )
        val node = nodes.single()
        assertEquals("certificate", node.status.state)
        assertEquals(1797010925L, node.status.lastSeen)
        assertEquals(true, node.certificatePinned)
    }

    @Test
    fun readsTheCertificateToReview() {
        val c = FzJson.decodeFromString(
            NodeCertificate.serializer(),
            """{"pinned": null, "certificate": {"fingerprint": "ab12", "subject": "atelier.example", "names": ["atelier.example"],
               "issuer": "Atelier", "not_before": 1, "not_after": 1804783695, "self_signed": true}}""",
        )
        assertNull(c.pinned)
        assertEquals(1804783695L, c.certificate.notAfter)
        assertEquals(true, c.certificate.selfSigned)
    }
}
