package com.breezone.app.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.UIKitViewController
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.coroutines.delay
import platform.AVFoundation.AVLayerVideoGravityResizeAspect
import platform.AVFoundation.AVPlayer
import platform.AVFoundation.AVPlayerItemStatusFailed
import platform.AVFoundation.AVPlayerTimeControlStatusPlaying
import platform.AVFoundation.currentItem
import platform.AVFoundation.pause
import platform.AVFoundation.play
import platform.AVFoundation.replaceCurrentItemWithPlayerItem
import platform.AVFoundation.setMuted
import platform.AVFoundation.timeControlStatus
import platform.AVKit.AVPlayerViewController
import platform.Foundation.NSURL

@OptIn(ExperimentalForeignApi::class)
@Composable
actual fun LiveVideo(url: String, modifier: Modifier, onPlaying: () -> Unit, onFailed: () -> Unit) {
    val playing by rememberUpdatedState(onPlaying)
    val failed by rememberUpdatedState(onFailed)
    val player = remember(url) { NSURL.URLWithString(url)?.let { AVPlayer(uRL = it) }?.apply { setMuted(true) } }
    // AVPlayer tells its state by key-value observing: a look a few times a second is enough here.
    LaunchedEffect(player) {
        if (player == null) {
            failed()
            return@LaunchedEffect
        }
        player.play()
        var told = false
        while (true) {
            if (!told && player.timeControlStatus == AVPlayerTimeControlStatusPlaying) {
                told = true
                playing()
            }
            if (player.currentItem?.status == AVPlayerItemStatusFailed) {
                failed()
                break
            }
            delay(300)
        }
    }
    DisposableEffect(player) {
        onDispose {
            player?.pause()
            player?.replaceCurrentItemWithPlayerItem(null)
        }
    }
    UIKitViewController(
        factory = {
            AVPlayerViewController().apply {
                this.player = player
                showsPlaybackControls = false
                videoGravity = AVLayerVideoGravityResizeAspect
            }
        },
        modifier = modifier,
    )
}
