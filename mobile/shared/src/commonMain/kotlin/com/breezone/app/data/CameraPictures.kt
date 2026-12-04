package com.breezone.app.data

import androidx.compose.ui.graphics.ImageBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.io.buffered
import kotlinx.io.files.Path
import kotlinx.io.files.SystemFileSystem
import kotlinx.io.readByteArray
import org.jetbrains.compose.resources.decodeToImageBitmap

/**
 * The last picture read of each camera, in memory and in the cache directory, so that the screen
 * shows it at once when coming back to it, even after the app restarted.
 * Read and written from the main thread; only the disk work runs elsewhere.
 */
object CameraPictures {
    private val memory = mutableMapOf<String, ImageBitmap>()

    private fun key(serverId: String, deviceId: Long) = "$serverId-$deviceId"
    private fun folder() = cacheDirectory()?.let { Path(it, "camera-pictures") }
    private fun file(key: String) = folder()?.let { Path(it, "$key.jpg") }

    fun cached(serverId: String, deviceId: Long): ImageBitmap? = memory[key(serverId, deviceId)]

    /** The picture kept from an earlier visit, read from disk when not in memory. */
    suspend fun load(serverId: String, deviceId: Long): ImageBitmap? {
        val key = key(serverId, deviceId)
        memory[key]?.let { return it }
        val image = withContext(Dispatchers.Default) {
            runCatching {
                val path = file(key)?.takeIf { SystemFileSystem.exists(it) } ?: return@runCatching null
                SystemFileSystem.source(path).buffered().use { it.readByteArray() }.decodeToImageBitmap()
            }.getOrNull()
        }
        if (image != null) memory[key] = image
        return image
    }

    /** Decodes a picture just read from the server, and keeps it. */
    suspend fun save(serverId: String, deviceId: Long, bytes: ByteArray): ImageBitmap {
        val key = key(serverId, deviceId)
        val image = withContext(Dispatchers.Default) {
            val image = bytes.decodeToImageBitmap()
            runCatching {
                val dir = folder() ?: return@runCatching
                SystemFileSystem.createDirectories(dir)
                SystemFileSystem.sink(Path(dir, "$key.jpg")).buffered().use { it.write(bytes) }
            }.onFailure { logError("picture of camera $deviceId not kept", it) }
            image
        }
        memory[key] = image
        return image
    }

    /** Forgets the pictures of a server the app no longer follows. */
    fun forget(serverId: String) {
        memory.keys.removeAll { it.startsWith("$serverId-") }
        val _ = runCatching {
            val dir = folder()?.takeIf { SystemFileSystem.exists(it) } ?: return
            SystemFileSystem.list(dir).filter { it.name.startsWith("$serverId-") }.forEach { SystemFileSystem.delete(it) }
        }
    }
}
