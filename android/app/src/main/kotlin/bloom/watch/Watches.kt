package bloom.watch

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import bloom.CoverAsk
import bloom.Credentials
import bloom.Graph
import bloom.Handed
import bloom.Home
import bloom.Order
import bloom.PageAsk
import bloom.PlaysHeard
import bloom.R
import bloom.Shelf
import bloom.SongPage
import bloom.Wire
import bloom.core.Playlist
import bloom.core.Song
import bloom.data.CoverSize
import bloom.data.ForYou
import bloom.data.coverRequest
import bloom.playback.CarMenu
import bloom.playback.Desk
import bloom.ui.mixPicture
import coil3.SingletonImageLoader
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.IOException
import java.io.OutputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Answers what a watch asks. It only speaks first while someone is looking at Bloom on the watch. */
class Watches(private val graph: Graph) {
    private val menu = CarMenu(graph) { }
    private val desk = Desk(graph, ::page)
    private val looking = HashMap<String, Long>()
    private var telling: Job? = null

    /** Sends a message to a watch. */
    var post: (node: String, path: String, body: ByteArray) -> Unit = { _, _, _ -> }

    private suspend fun page(id: String): SongPage {
        val page = menu.page(id) ?: throw IOException("Nothing there")
        return SongPage(id, page.name.orEmpty(), page.songs, page.songs.size)
    }

    suspend fun answer(node: String, path: String, body: ByteArray): ByteArray = withContext(Dispatchers.Main.immediate) {
        graph.playback.restoreNow()
        when (path) {
            Wire.NOW -> {
                look(node)
                now()
            }
            Wire.DO -> {
                val problem = try {
                    desk.obey(Wire.unpack<Order>(body))
                    null
                } catch (error: IOException) {
                    error.message ?: "Can't reach the server"
                }
                look(node)
                Wire.pack(desk.now().let { if (problem != null) it.copy(problem = problem) else it })
            }
            Wire.HOME -> Wire.pack(home())
            Wire.PAGE -> {
                val ask = Wire.unpack<PageAsk>(body)
                val page = page(ask.id)
                Wire.pack(page.copy(songs = page.songs.drop(ask.from).take(Wire.PAGE_SIZE)))
            }
            Wire.QUEUE -> Wire.pack(desk.upcoming())
            Wire.TAKE -> {
                val saved = graph.playback.snapshot()
                val playing = graph.playback.playing.value
                graph.playback.pause()
                Wire.packQueue(saved, playing)
            }
            Wire.GIVE -> {
                val handed = Wire.unpack<Handed>(body)
                graph.playback.take(handed.saved, handed.playing)
                look(node)
                now()
            }
            Wire.ACCOUNT -> Wire.pack(
                graph.accounts.current.value?.let { Credentials(it.address, it.user, graph.accounts.password(it)) } ?: Credentials("", "", ""),
            )
            Wire.READY -> Wire.pack(ready())
            Wire.PLAYS -> {
                graph.plays.receive(Wire.unpack<PlaysHeard>(body).plays)
                ByteArray(0)
            }
            Wire.COVER -> cover(Wire.unpack(body))
            else -> throw IOException("Unknown request $path")
        }
    }

    fun bye(node: String) {
        looking.remove(node)
        if (looking.isEmpty()) telling?.cancel()
    }

    private fun now() = Wire.pack(desk.now())

    /** The watch asks again now and then, so one that ran out of battery is forgotten. */
    private fun look(node: String) {
        looking[node] = System.currentTimeMillis() + PATIENCE
        if (telling?.isActive == true) return
        telling = graph.scope.launch {
            desk.changes.collect {
                val time = System.currentTimeMillis()
                looking.values.removeAll { it < time }
                if (looking.isEmpty()) return@collect telling?.cancel() ?: Unit
                val body = now()
                for (one in looking.keys) post(one, Wire.NOW, body)
            }
        }
    }

    private suspend fun home() = Home(
        menu.playlists().map { it.shelf() },
        menu.mixes().filter { it.songs.isNotEmpty() }.map {
            Shelf("${CarMenu.MIX}${it.id}", it.name, it.note, if (mixPicture(it.id) != null) ART + it.id else it.cover, it.songs.size)
        },
        Shelf(CarMenu.FAVORITES, "Favorites", cover = ART + CarMenu.FAVORITES),
    )

    private fun Playlist.shelf() = Shelf("${CarMenu.PLAYLIST}$id", name, cover = coverArt, count = songCount)

    /** What the watch keeps for when it is alone: what comes next and what is heard the most. */
    private suspend fun ready(): List<SongPage> {
        val queue = graph.playback.queue.value
        val next = queue.items.drop(queue.cursor).take(50).map { it.song }
        val lists = mutableListOf(SongPage("ready/queue", "Your queue", next, next.size))
        for (id in listOf("${CarMenu.MIX}${ForYou.REPEAT}", CarMenu.FAVORITES)) {
            val page = try {
                page(id)
            } catch (_: IOException) {
                continue
            }
            val songs = page.songs.take(50)
            lists += SongPage("ready/$id", page.name, songs, songs.size)
        }
        return lists.filter { it.songs.isNotEmpty() }
    }

    private suspend fun cover(ask: CoverAsk): ByteArray {
        val art = ask.id.takeIf { it.startsWith(ART) }?.removePrefix(ART)
        val full = if (art != null) withContext(Dispatchers.IO) {
            BitmapFactory.decodeResource(graph.app.resources, mixPicture(art) ?: R.drawable.mix_favorites)
        } else {
            val request = coverRequest(graph.app, ask.id, if (ask.px <= CoverSize.Small.px) CoverSize.Small else CoverSize.Large) ?: throw IOException("No account")
            val result = SingletonImageLoader.get(graph.app).execute(request.newBuilder().size(ask.px).allowHardware(false).build())
            (result as? SuccessResult)?.image?.toBitmap() ?: throw IOException("No cover")
        }
        return withContext(Dispatchers.Default) {
            val scale = ask.px.toFloat() / minOf(full.width, full.height)
            val small = if (scale >= 1f) full else Bitmap.createScaledBitmap(full, (full.width * scale).toInt(), (full.height * scale).toInt(), true)
            ByteArrayOutputStream().also { small.compress(Bitmap.CompressFormat.JPEG, 82, it) }.toByteArray()
        }
    }

    /** Writes a song for the watch: its remaining length, or -1 if it can't be had, and then the bytes. */
    @OptIn(UnstableApi::class)
    fun audio(path: String, out: OutputStream) {
        val (bitRate, from, id) = path.removePrefix("${Wire.AUDIO}/").split('/', limit = 3)
        val data = DataOutputStream(out)
        // The length helps to pick a copy that is already here.
        val known = graph.playback.queue.value.items.find { it.song.id == id }?.song
        val (source, length) = try {
            graph.audio.open(Song(id, duration = known?.duration ?: 0), bitRate.toInt(), from.toLong())
        } catch (_: IOException) {
            data.writeLong(FAILED)
            return
        }
        try {
            data.writeLong(if (length == C.LENGTH_UNSET.toLong()) UNKNOWN else length)
            val buffer = ByteArray(32 * 1024)
            while (true) {
                val read = source.read(buffer, 0, buffer.size)
                if (read == C.RESULT_END_OF_INPUT) break
                data.write(buffer, 0, read)
            }
        } finally {
            source.close()
        }
    }

    private companion object {
        const val PATIENCE = 10 * 60_000L
        const val ART = "art:"
        const val FAILED = -1L
        const val UNKNOWN = -2L
    }
}
