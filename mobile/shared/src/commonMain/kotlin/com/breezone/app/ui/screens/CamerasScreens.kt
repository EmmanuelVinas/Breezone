package com.breezone.app.ui.screens

import com.breezone.app.ui.home.installationDevices
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.ApiException
import com.breezone.app.data.CameraPictures
import com.breezone.app.data.CameraState
import com.breezone.app.data.DeviceView
import com.breezone.app.data.Hub
import com.breezone.app.data.LiveOpened
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.TraitIds
import com.breezone.app.data.logError
import com.breezone.app.resources.*
import com.breezone.app.ui.components.LiveVideo
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.relativeTime
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

private fun DeviceView.camera() = stateAs(CameraState.serializer()) ?: CameraState()

private sealed interface Picture {
    data object Loading : Picture
    data class Shown(val image: ImageBitmap) : Picture
    data object Failed : Picture
    data object None : Picture
}

/** The camera's picture, read again when the camera has a newer one; the previous one (or the one kept from an earlier visit) stays meanwhile. */
@Composable
private fun cameraPicture(hub: Hub, serverId: String, d: DeviceView): Picture {
    val imageAt = d.camera().imageAt
    var picture by remember(serverId, d.id) { mutableStateOf<Picture>(CameraPictures.cached(serverId, d.id)?.let(Picture::Shown) ?: Picture.Loading) }
    LaunchedEffect(serverId, d.id, imageAt) {
        if (picture !is Picture.Shown) CameraPictures.load(serverId, d.id)?.let { picture = Picture.Shown(it) }
        if (imageAt == null) {
            if (picture !is Picture.Shown) picture = Picture.None
            return@LaunchedEffect
        }
        val api = hub.api(serverId) ?: return@LaunchedEffect
        picture = try {
            Picture.Shown(CameraPictures.save(serverId, d.id, api.picture(d.id)))
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            logError("picture of camera ${d.id} not read", e)
            if (picture is Picture.Shown) picture else Picture.Failed
        }
    }
    return picture
}

@Composable
private fun OnlineLabel(online: Boolean) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(8.dp).clip(CircleShape).background(if (online) Fz.colors.success else Fz.colors.muted))
        Spacer(Modifier.width(6.dp))
        Text(stringResource(if (online) Res.string.camera_online else Res.string.camera_offline), fontSize = 12.sp, color = Fz.colors.muted)
    }
}

@Composable
private fun CameraCard(hub: Hub, serverId: String, d: DeviceView, onLive: (Long) -> Unit) {
    val s = d.camera()
    val picture = cameraPicture(hub, serverId, d)
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(Fz.colors.card)) {
        Box(Modifier.fillMaxWidth().aspectRatio(16f / 9f).background(MaterialTheme.colorScheme.surfaceVariant), contentAlignment = Alignment.Center) {
            when (picture) {
                is Picture.Shown -> Image(picture.image, stringResource(Res.string.camera_live_of, d.name), Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
                Picture.Loading -> CircularProgressIndicator(Modifier.size(24.dp), strokeWidth = 2.dp)
                Picture.Failed -> Muted(stringResource(Res.string.camera_picture_failed))
                Picture.None -> Muted(stringResource(if (s.live == true) Res.string.camera_no_picture else Res.string.camera_no_picture_yet))
            }
            if (s.motion) {
                Text(
                    stringResource(Res.string.camera_motion),
                    Modifier.align(Alignment.TopStart).padding(10.dp).clip(CircleShape).background(Fz.colors.warning).padding(horizontal = 10.dp, vertical = 3.dp),
                    color = Color.White,
                    fontSize = 12.sp,
                )
            }
            if (s.live == true) {
                Button(onClick = { onLive(d.id) }, modifier = Modifier.align(Alignment.BottomEnd).padding(10.dp), shape = CircleShape) {
                    Icon(FzIcons.Play, null, Modifier.size(14.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(stringResource(Res.string.camera_live))
                }
            }
        }
        Column(Modifier.padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(d.name, Modifier.weight(1f), style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                OnlineLabel(s.online)
            }
            val event = s.lastEvent
            if (event != null && s.lastEventAt != null) Muted("$event · ${relativeTime(s.lastEventAt)}")
        }
    }
}

/** The cameras and doorbells: their picture, and the live view of those with a stream. */
@Composable
fun CamerasScreen(serverId: String, installationId: Long?, onLive: (Long) -> Unit) {
    val hub = koinInject<Hub>()
    val data = installationDevices(serverId, installationId)
    val cameras = data.withTrait(TraitIds.CAMERA).sortedWith(compareByDescending<DeviceView> { it.kind == "doorbell" }.thenBy { it.name })
    LaunchedEffect(serverId) { hub.followDevices(serverId) }
    val online = cameras.count { it.camera().online }
    Scaffold(topBar = { FzTopBar(stringResource(Res.string.house_cameras), pluralStringResource(Res.plurals.cameras_online_of, cameras.size, cameras.size, online)) }) { padding ->
        FzPullRefresh({ hub.reload(serverId) }, Modifier.fillMaxSize(), top = padding.calculateTopPadding()) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (data.loaded && cameras.isEmpty()) item(key = "empty", contentType = "note") { SectionCard { Muted(stringResource(Res.string.cameras_empty)) } }
                items(cameras, key = { it.id }, contentType = { "camera" }) { d -> CameraCard(hub, serverId, d, onLive) }
            }
        }
    }
}

private sealed interface Live {
    data object Connecting : Live
    data class Ready(val opened: LiveOpened, val playing: Boolean) : Live
    data class Failed(val message: String?) : Live
    data object Hevc : Live
}

/** The live view of a camera, through the server; full screen hides the bars. */
@Composable
fun CameraLiveScreen(serverId: String, deviceId: Long, onBack: () -> Unit) {
    val hub = koinInject<Hub>()
    val all by hub.devices.collectAsState()
    val d = all[serverId]?.devices?.firstOrNull { it.id == deviceId }
    var attempt by remember { mutableIntStateOf(0) }
    var live by remember { mutableStateOf<Live>(Live.Connecting) }
    var full by remember { mutableStateOf(false) }
    LaunchedEffect(serverId, deviceId, attempt) {
        live = Live.Connecting
        val api = hub.api(serverId) ?: return@LaunchedEffect
        live = try {
            Live.Ready(api.openLive(deviceId), playing = false)
        } catch (e: CancellationException) {
            throw e
        } catch (e: ApiException) {
            logError("live view of camera $deviceId not opened", e)
            Live.Failed(e.message)
        } catch (e: Exception) {
            logError("live view of camera $deviceId not opened", e)
            Live.Failed(null)
        }
    }
    val player: @Composable (Modifier) -> Unit = { modifier ->
        Box(modifier.background(Color.Black), contentAlignment = Alignment.Center) {
            val current = live
            if (current is Live.Ready) {
                val base = hub.api(serverId)?.base.orEmpty()
                LiveVideo(
                    url = base + current.opened.url,
                    modifier = Modifier.fillMaxSize(),
                    onPlaying = { live = current.copy(playing = true) },
                    onFailed = { live = if (current.opened.hevc) Live.Hevc else Live.Failed(null) },
                )
                if (current.playing) {
                    Text(
                        stringResource(Res.string.camera_live_badge),
                        Modifier.align(Alignment.TopStart).padding(10.dp).clip(CircleShape).background(MaterialTheme.colorScheme.error).padding(horizontal = 10.dp, vertical = 4.dp),
                        color = Color.White,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }
            if (current !is Live.Ready || !current.playing) {
                Column(Modifier.padding(16.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    when (current) {
                        Live.Connecting, is Live.Ready -> {
                            CircularProgressIndicator(Modifier.size(24.dp), color = Color.White, strokeWidth = 2.dp)
                            Text(stringResource(Res.string.camera_connecting), color = Color.White, fontSize = 13.sp)
                        }
                        Live.Hevc -> Text(stringResource(Res.string.camera_hevc), color = Color.White, fontSize = 13.sp, textAlign = TextAlign.Center)
                        is Live.Failed -> {
                            Text(current.message ?: stringResource(Res.string.camera_failed), color = Color.White, fontSize = 13.sp, textAlign = TextAlign.Center)
                            OutlinedButton(onClick = { attempt++ }, shape = Fz.shapes.button) { Text(stringResource(Res.string.camera_retry), color = Color.White) }
                        }
                    }
                }
            }
        }
    }
    if (full) {
        Box(Modifier.fillMaxSize().background(Color.Black)) {
            player(Modifier.fillMaxSize())
            OutlinedButton(onClick = { full = false }, modifier = Modifier.align(Alignment.TopEnd).padding(16.dp), shape = Fz.shapes.button) {
                Icon(FzIcons.Minimize2, stringResource(Res.string.common_close), Modifier.size(16.dp), tint = Color.White)
            }
        }
        return
    }
    Scaffold(topBar = { FzTopBar(d?.name ?: stringResource(Res.string.house_cameras), stringResource(Res.string.camera_live_subtitle), onBack) }) { padding ->
        Column(
            Modifier.fillMaxSize().padding(top = padding.calculateTopPadding() + 4.dp, start = 16.dp, end = 16.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            player(Modifier.fillMaxWidth().aspectRatio(16f / 9f).clip(RoundedCornerShape(20.dp)))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedButton(onClick = onBack, shape = Fz.shapes.button) {
                    Icon(FzIcons.Image, null, Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(stringResource(Res.string.camera_still))
                }
                OutlinedButton(onClick = { full = true }, enabled = (live as? Live.Ready)?.playing == true, shape = Fz.shapes.button) {
                    Icon(FzIcons.Maximize2, null, Modifier.size(16.dp))
                    Spacer(Modifier.width(6.dp))
                    Text(stringResource(Res.string.camera_fullscreen))
                }
            }
            Muted(stringResource(Res.string.camera_shared))
        }
    }
}
