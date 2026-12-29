package bloom.wear

import bloom.CoverAsk
import bloom.Wire
import coil3.ImageLoader
import coil3.decode.DataSource
import coil3.decode.ImageSource
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.fetch.SourceFetchResult
import coil3.key.Keyer
import coil3.request.Options
import java.io.File
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import okhttp3.Request
import okio.FileSystem
import okio.Path.Companion.toOkioPath

/** A cover, no bigger than it is shown. */
data class Art(val id: String, val px: Int) {
    companion object {
        const val ROW = 88
        const val CARD = 230
        const val FULL = 450
    }
}

/** Covers come already small from the phone, once, and stay on the watch. */
class Covers(private val graph: Graph) {
    private val folder = graph.app.cacheDir.resolve("covers").apply { mkdirs() }
    /** Orders and answers must not wait behind a queue of pictures. */
    private val turns = Semaphore(2)

    fun cached(art: Art): File? =
        folder.resolve("${art.id.hashCode().toUInt()}-${art.id.length}-${art.px}.jpg").takeIf { it.exists() }

    suspend fun file(art: Art): File {
        val file = folder.resolve("${art.id.hashCode().toUInt()}-${art.id.length}-${art.px}.jpg")
        if (withContext(Dispatchers.IO) { file.exists() }) return file
        val bytes = turns.withPermit { fetch(art) }
        withContext(Dispatchers.IO) {
            val part = File(file.path + ".part")
            part.writeBytes(bytes)
            part.renameTo(file)
        }
        return file
    }

    private suspend fun fetch(art: Art): ByteArray {
        try {
            if (graph.phone.near.value != false) return graph.phone.ask(Wire.COVER, Wire.pack(CoverAsk(art.id, art.px)))
        } catch (error: IOException) {
            if (art.id.startsWith("art:")) throw error
        }
        val account = graph.accounts.current.value?.takeUnless { art.id.startsWith("art:") } ?: throw IOException("No cover")
        val request = Request.Builder().url(graph.accounts.client(account).coverUrl(art.id, art.px)).build()
        return runInterruptible(Dispatchers.IO) {
            graph.http.newCall(request).execute().use {
                if (!it.isSuccessful || it.body.contentType()?.type != "image") throw IOException("No cover")
                it.body.bytes()
            }
        }
    }

    /** Run while charging: the oldest covers go once there are too many. */
    fun tidy() {
        val files = folder.listFiles().orEmpty().sortedByDescending { it.lastModified() }
        var total = 0L
        for (file in files) {
            total += file.length()
            if (total > 40L * 1024 * 1024) file.delete()
        }
    }
}

object ArtKeyer : Keyer<Art> {
    override fun key(data: Art, options: Options) = "${data.id}/${data.px}"
}

class ArtFetcher(private val art: Art, private val covers: Covers) : Fetcher {
    override suspend fun fetch(): FetchResult =
        SourceFetchResult(ImageSource(covers.file(art).toOkioPath(), FileSystem.SYSTEM), "image/jpeg", DataSource.DISK)

    class Factory(private val covers: Covers) : Fetcher.Factory<Art> {
        override fun create(data: Art, options: Options, imageLoader: ImageLoader) = ArtFetcher(data, covers)
    }
}
