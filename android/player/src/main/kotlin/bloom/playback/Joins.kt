package bloom.playback

import bloom.Engine
import bloom.core.Join
import bloom.core.SubsonicClient
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** The music between two songs, made by the server. Only the last few are kept. */
class Joins(private val graph: Engine) {
    class Ready(val join: Join, val file: File)

    private val folder by lazy { graph.app.cacheDir.resolve("joins").apply { deleteRecursively(); mkdirs() } }
    private val kept = LinkedHashMap<Pair<String, String>, Ready>()
    private var made = 0

    fun known(song: String, next: String) = kept[song to next]?.takeIf { it.file.exists() }

    fun spoiled(join: Join) {
        kept.entries.removeAll { it.value.join === join }
    }

    /** Null if the server needs too long. */
    suspend fun find(client: SubsonicClient, song: String, next: String): Ready? {
        known(song, next)?.let { return it }
        repeat(12) {
            client.mix(song, next)?.let { join ->
                val file = withContext(Dispatchers.IO) { folder.resolve("${made++}.m4a") }
                client.mixAudio(song, next, file)
                kept[song to next] = Ready(join, file)
                while (kept.size > 3) kept.remove(kept.keys.first())?.file?.delete()
                return kept[song to next]
            }
            delay(10_000)
        }
        return null
    }
}
