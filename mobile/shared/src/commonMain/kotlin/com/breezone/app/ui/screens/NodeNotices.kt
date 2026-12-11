package com.breezone.app.ui.screens

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.Hub
import com.breezone.app.data.LinkedNode
import com.breezone.app.data.NodeCertificate
import com.breezone.app.data.ServerState
import com.breezone.app.data.fingerprintText
import com.breezone.app.resources.Res
import com.breezone.app.resources.node_certificate_accepted
import com.breezone.app.resources.node_certificate_advice
import com.breezone.app.resources.node_certificate_changed
import com.breezone.app.resources.node_certificate_fingerprint
import com.breezone.app.resources.node_certificate_invalid
import com.breezone.app.resources.node_certificate_issuer
import com.breezone.app.resources.node_certificate_none
import com.breezone.app.resources.node_certificate_presented
import com.breezone.app.resources.node_certificate_self_signed
import com.breezone.app.resources.node_certificate_until
import com.breezone.app.resources.node_certificate_why
import com.breezone.app.resources.node_expired
import com.breezone.app.resources.node_later
import com.breezone.app.resources.node_offline
import com.breezone.app.resources.node_review
import com.breezone.app.resources.node_revoked
import com.breezone.app.resources.node_stale
import com.breezone.app.resources.node_tell_admin
import com.breezone.app.resources.node_trust
import com.breezone.app.ui.components.Notice
import com.breezone.app.ui.components.NoticeAction
import com.breezone.app.ui.day
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.relativeTime
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

@Composable
private fun LinkedNode.problem(): String? = when (status.state) {
    "certificate" -> stringResource(if (certificatePinned) Res.string.node_certificate_changed else Res.string.node_certificate_invalid, name)
    "offline", "error" -> stringResource(Res.string.node_offline, name)
    "revoked" -> stringResource(Res.string.node_revoked, name)
    "expired" -> stringResource(Res.string.node_expired, name)
    else -> null
}

/** One notice per linked server that no longer answers: its devices are no longer updated. */
@Composable
fun nodeNotices(server: ServerState?, onReview: (LinkedNode) -> Unit): List<Notice> {
    if (server == null) return emptyList()
    val admin = server.user?.isAdmin == true
    return server.nodes.mapNotNull { node ->
        val title = node.problem() ?: return@mapNotNull null
        val certificate = node.status.state == "certificate"
        val stale = stringResource(Res.string.node_stale, relativeTime(node.status.lastSeen))
        Notice(
            key = "node-${server.account.id}-${node.id}",
            title = title,
            text = if (certificate && !admin) "$stale ${stringResource(Res.string.node_tell_admin)}" else stale,
            icon = if (certificate) FzIcons.ShieldAlert else FzIcons.TriangleAlert,
            action = if (certificate && admin) NoticeAction(stringResource(Res.string.node_review)) { onReview(node) } else null,
        )
    }
}

/** The certificate a linked server presents now, next to the one trusted so far, before trusting it. */
@Composable
fun NodeCertificateDialog(serverId: String, node: LinkedNode, onClose: () -> Unit) {
    val hub = koinInject<Hub>()
    val scope = rememberCoroutineScope()
    var current by remember(node.id) { mutableStateOf<NodeCertificate?>(null) }
    var error by remember(node.id) { mutableStateOf<String?>(null) }
    var trusting by remember { mutableStateOf(false) }
    LaunchedEffect(serverId, node.id) {
        try {
            current = hub.api(serverId)?.nodeCertificate(node.id)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message
        }
    }
    AlertDialog(
        onDismissRequest = onClose,
        icon = { androidx.compose.material3.Icon(FzIcons.ShieldAlert, null, tint = Fz.colors.warning) },
        title = { Text(node.problem() ?: node.name) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text(stringResource(Res.string.node_certificate_why, node.name), style = MaterialTheme.typography.bodyMedium)
                val c = current
                when {
                    error != null -> Text(error!!, color = MaterialTheme.colorScheme.error)
                    c == null -> Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
                    else -> {
                        CertificateBox(stringResource(Res.string.node_certificate_accepted), highlighted = false) {
                            Field(stringResource(Res.string.node_certificate_fingerprint), c.pinned?.let(::fingerprintText) ?: stringResource(Res.string.node_certificate_none), mono = c.pinned != null)
                        }
                        CertificateBox(stringResource(Res.string.node_certificate_presented), highlighted = true) {
                            val p = c.certificate
                            Field(stringResource(Res.string.node_certificate_issuer), if (p.selfSigned) stringResource(Res.string.node_certificate_self_signed) else p.issuer ?: "—")
                            Field(stringResource(Res.string.node_certificate_until), p.notAfter?.let(::day) ?: "—")
                            Field(stringResource(Res.string.node_certificate_fingerprint), fingerprintText(p.fingerprint), mono = true)
                        }
                    }
                }
                Text(stringResource(Res.string.node_certificate_advice, node.name), style = MaterialTheme.typography.bodySmall)
            }
        },
        dismissButton = { TextButton(onClick = onClose) { Text(stringResource(Res.string.node_later)) } },
        confirmButton = {
            TextButton(
                enabled = current != null && !trusting,
                onClick = {
                    val fingerprint = current?.certificate?.fingerprint ?: return@TextButton
                    trusting = true
                    scope.launch {
                        try {
                            hub.trustNodeCertificate(serverId, node.id, fingerprint)
                            onClose()
                        } catch (e: CancellationException) {
                            throw e
                        } catch (e: Exception) {
                            // It changed meanwhile, or the server refused: read it again.
                            error = e.message
                            current = runCatching { hub.api(serverId)?.nodeCertificate(node.id) }.getOrNull()
                            if (current != null) error = null
                        } finally {
                            trusting = false
                        }
                    }
                },
            ) { Text(stringResource(Res.string.node_trust)) }
        },
    )
}

@Composable
private fun CertificateBox(title: String, highlighted: Boolean, content: @Composable () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .border(1.dp, if (highlighted) Fz.colors.warning.copy(alpha = .45f) else Fz.colors.muted.copy(alpha = .25f), RoundedCornerShape(14.dp))
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(title, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
        content()
    }
}

@Composable
private fun Field(label: String, value: String, mono: Boolean = false) {
    Row { Caption(label) }
    Text(value, fontSize = if (mono) 11.sp else 14.sp, fontFamily = if (mono) FontFamily.Monospace else null)
}
