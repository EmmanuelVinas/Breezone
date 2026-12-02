package com.breezone.app.data

import kotlinx.serialization.Serializable

/** The live view of a camera (`POST /api/devices/{id}/live`): its HLS playlist, and what its video is. */
@Serializable
data class LiveOpened(
    /** `/live/{token}/index.m3u8`, relative to the server. */
    val url: String,
    /** RFC 6381 (`avc1.4D401F`, `hvc1.1.6.L93.B0`). */
    val codec: String,
    val width: Int = 0,
    val height: Int = 0,
) {
    val hevc get() = codec.startsWith("hvc") || codec.startsWith("hev")
}
