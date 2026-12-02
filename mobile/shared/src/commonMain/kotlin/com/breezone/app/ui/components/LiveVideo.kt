package com.breezone.app.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/** The live video of a camera at [url] (HLS from the server), muted. */
@Composable
expect fun LiveVideo(url: String, modifier: Modifier, onPlaying: () -> Unit, onFailed: () -> Unit)
