package com.breezone.app.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.clickable
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.breezone.app.data.CloudInstallation
import com.breezone.app.data.LinkedNode
import com.breezone.app.data.Hub
import com.breezone.app.data.ServerState
import com.breezone.app.data.STORE_URLS
import com.breezone.app.data.UpdateNeeded
import com.breezone.app.data.Live
import com.breezone.app.APP_VERSION
import com.breezone.app.resources.*
import com.breezone.app.ui.components.InstallationCard
import com.breezone.app.ui.components.Notice
import com.breezone.app.ui.components.NoticeAction
import com.breezone.app.ui.components.NoticeCard
import com.breezone.app.ui.components.RemoteInstallationCard
import com.breezone.app.ui.components.StatusDot
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

private const val TYPE_HEADER = "header"
private const val TYPE_NOTICE = "notice"
private const val TYPE_LOADING = "loading"
private const val TYPE_INSTALLATION = "installation"
private const val TYPE_REMOTE = "remote"
private const val TYPE_EMPTY = "empty"

@Composable
fun HomeScreen(onOpenInstallation: (serverId: String, installationId: Long) -> Unit, onReauth: (String) -> Unit, onAddServer: () -> Unit, onBack: (() -> Unit)? = null) {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    var remoteInfo by remember { mutableStateOf<CloudInstallation?>(null) }
    val multi = servers.size > 1
    val allNames = servers.flatMap { s -> s.installations.map { it.name.lowercase() } }.toSet()
    val remote = servers.flatMap { it.remote }.distinctBy { it.cloudId }.filter { it.name.lowercase() !in allNames }
    val loading = servers.isNotEmpty() && servers.none { it.loaded } && servers.none { it.authRequired }
    val live = servers.isNotEmpty() && servers.filterNot { it.authRequired }.all { it.live == Live.Live }
    // Error of a server whose installations are shown but whose live channel fails.
    val liveProblem = servers.firstOrNull { it.loaded && it.live != Live.Live && it.error != null }?.let { "${it.account.label} : ${it.error}" }
    var showLiveProblem by remember { mutableStateOf(false) }
    if (showLiveProblem && liveProblem != null) {
        AlertDialog(
            onDismissRequest = { showLiveProblem = false },
            confirmButton = { TextButton(onClick = { showLiveProblem = false }) { Text(stringResource(Res.string.common_ok)) } },
            title = { Text(stringResource(Res.string.live_unavailable)) },
            text = { Text(liveProblem) },
        )
    }
    val expired = servers.filter { it.authRequired }
    val outdated = servers.filter { it.update != null }
    var storeFor by remember { mutableStateOf<ServerState?>(null) }
    storeFor?.let { StoreUpdateDialog(it) { storeFor = null } }
    var reviewing by remember { mutableStateOf<Pair<String, LinkedNode>?>(null) }
    val notices = expired.map { s ->
        Notice(
            key = "reauth-${s.account.id}",
            title = stringResource(Res.string.home_reauth_title, s.account.label),
            text = stringResource(Res.string.home_reauth_text),
            action = NoticeAction(stringResource(Res.string.home_reauth_button)) { onReauth(s.account.id) },
        )
    } + outdated.map { s ->
        Notice(
            key = "update-${s.account.id}",
            title = stringResource(if (s.update == UpdateNeeded.App) Res.string.update_app_title else Res.string.update_server_title, s.account.label),
            text = if (s.update == UpdateNeeded.App) appUpdateText(s) else stringResource(Res.string.update_server_text, s.serverVersion ?: "?"),
            action = if (s.update == UpdateNeeded.App) NoticeAction(stringResource(Res.string.update_app_store)) { storeFor = s } else null,
        )
    } + servers.flatMap { s -> nodeNotices(s) { node -> reviewing = s.account.id to node } }
    val empty = servers.isEmpty() || (!loading && servers.all { it.loaded && it.installations.isEmpty() } && remote.isEmpty())

    FzPullRefresh({ hub.reload() }, Modifier.fillMaxSize().statusBarsPadding()) {
        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            item(key = TYPE_HEADER, contentType = TYPE_HEADER) {
                Row(Modifier.fillMaxWidth().padding(bottom = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (onBack != null) {
                        androidx.compose.material3.IconButton(onClick = onBack, modifier = Modifier.padding(end = 4.dp)) {
                            Icon(FzIcons.ChevronLeft, stringResource(Res.string.common_back))
                        }
                    }
                    Text(stringResource(Res.string.home_title), style = MaterialTheme.typography.headlineMedium, modifier = Modifier.weight(1f))
                    if (servers.isNotEmpty()) {
                        // Installations loaded but no live channel: say why instead of "connecting…".
                        val blocked = !live && liveProblem != null
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            modifier = Modifier.clickable(enabled = blocked) { showLiveProblem = true },
                        ) {
                            StatusDot(online = live, unknown = !live && !blocked && servers.any { it.live == Live.Connecting })
                            Spacer(Modifier.size(6.dp))
                            Text(
                                stringResource(
                                    when {
                                        live -> Res.string.live_on
                                        blocked -> Res.string.live_unavailable
                                        else -> Res.string.live_connecting
                                    },
                                ),
                                style = MaterialTheme.typography.labelSmall,
                                color = Fz.colors.muted,
                            )
                        }
                    }
                }
            }
            items(notices, key = { it.key }, contentType = { TYPE_NOTICE }) { NoticeCard(it) }
            if (loading) {
                item(key = TYPE_LOADING, contentType = TYPE_LOADING) {
                    Row(Modifier.fillMaxWidth().padding(40.dp), horizontalArrangement = Arrangement.Center) { LoadingWave() }
                }
            }
            servers.forEach { s ->
                items(s.installations, key = { "${s.account.id}-${it.id}" }, contentType = { TYPE_INSTALLATION }) { inst ->
                    InstallationCard(inst, if (multi) s.account.label else null) { onOpenInstallation(s.account.id, inst.id) }
                }
            }
            items(remote, key = { "remote-${it.cloudId}" }, contentType = { TYPE_REMOTE }) { r ->
                RemoteInstallationCard(r) { remoteInfo = r }
            }
            if (empty) {
                item(key = TYPE_EMPTY, contentType = TYPE_EMPTY) {
                    SectionCard {
                        Icon(FzIcons.House, null, tint = Fz.colors.muted, modifier = Modifier.size(32.dp))
                        Text(stringResource(Res.string.home_empty_title), style = MaterialTheme.typography.titleMedium)
                        Muted(stringResource(if (servers.isEmpty()) Res.string.home_empty_no_server else Res.string.home_empty_text))
                        if (servers.isEmpty()) Button(onClick = onAddServer) { Text(stringResource(Res.string.home_add_server)) }
                    }
                }
            }
            item(key = "bottom-space", contentType = "space") { Spacer(Modifier.height(12.dp)) }
        }
    }

    reviewing?.let { (serverId, node) -> NodeCertificateDialog(serverId, node) { reviewing = null } }
    remoteInfo?.let { r ->
        AlertDialog(
            onDismissRequest = { remoteInfo = null },
            title = { Text(r.name) },
            text = { Text(stringResource(Res.string.home_remote_text)) },
            confirmButton = { TextButton(onClick = { remoteInfo = null }) { Text(stringResource(Res.string.common_close)) } },
        )
    }
}

/** Says why the app must be updated before sending to its store page. */
@Composable
internal fun StoreUpdateDialog(server: ServerState, onDismiss: () -> Unit) {
    val uriHandler = LocalUriHandler.current
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(Res.string.update_store_dialog_title)) },
        text = { Text(stringResource(Res.string.update_store_dialog_text, server.account.label, APP_VERSION)) },
        confirmButton = {
            TextButton(onClick = {
                onDismiss()
                STORE_URLS.firstOrNull { runCatching { uriHandler.openUri(it) }.isSuccess }
            }) { Text(stringResource(Res.string.update_store_dialog_confirm)) }
        },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(Res.string.update_store_later)) } },
    )
}

/** Why the app must be updated for this server, with the version it asks for when it tells. */
@Composable
internal fun appUpdateText(s: ServerState): String =
    s.minAppVersion?.let { stringResource(Res.string.update_app_version_text, it, APP_VERSION) }
        ?: stringResource(Res.string.update_app_text)
