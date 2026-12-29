package bloom

import bloom.core.BloomJson
import bloom.core.PlayRecord
import bloom.core.QueueItem
import bloom.core.Repeat
import bloom.core.Song
import bloom.playback.SavedQueue
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.util.zip.GZIPInputStream
import java.util.zip.GZIPOutputStream
import kotlinx.serialization.Serializable

/** What the phone and the watch say to each other. A message holds 100 kB at most, so everything is short and compressed. */
object Wire {
    const val NOW = "/now"
    const val BYE = "/bye"
    const val DO = "/do"
    const val HOME = "/home"
    const val PAGE = "/page"
    const val QUEUE = "/queue"
    const val TAKE = "/take"
    const val GIVE = "/give"
    const val ACCOUNT = "/account"
    const val READY = "/ready"
    const val PLAYS = "/plays"
    const val COVER = "/cover"
    const val AUDIO = "/audio"
    const val PHONE = "bloom_phone"
    const val PAGE_SIZE = 300
    private const val MOST = 90_000

    inline fun <reified T> pack(value: T): ByteArray = zip(BloomJson.encodeToString(value))
    inline fun <reified T> unpack(bytes: ByteArray): T = BloomJson.decodeFromString(unzip(bytes))

    fun zip(text: String): ByteArray = ByteArrayOutputStream().also { out -> GZIPOutputStream(out).use { it.write(text.toByteArray()) } }.toByteArray()
    fun unzip(bytes: ByteArray) = GZIPInputStream(ByteArrayInputStream(bytes)).use { String(it.readBytes()) }

    /** A queue too long to send goes without its ends. */
    fun packQueue(saved: SavedQueue, playing: Boolean): ByteArray {
        var most = 800
        while (true) {
            val bytes = pack(Handed(saved.around(most), playing))
            if (bytes.size <= MOST || most <= 25) return bytes
            most /= 2
        }
    }

    private fun SavedQueue.around(most: Int): SavedQueue {
        if (queue.items.size <= most) return this
        val from = (queue.cursor - most / 10).coerceAtLeast(0)
        val items = queue.items.drop(from).take(most)
        val left = items.mapTo(HashSet()) { it.uid }
        return copy(queue = queue.copy(items = items, cursor = queue.cursor - from, unshuffled = queue.unshuffled?.filter { it.uid in left }))
    }
}

/** What a player is doing, wherever it is. */
@Serializable
data class Now(
    val signedIn: Boolean = true, val song: Song? = null, val uid: Long = 0, val playing: Boolean = false, val waiting: Boolean = false,
    val position: Long = 0, val duration: Long = 0, val favourite: Boolean = false, val shuffled: Boolean = false, val repeat: Repeat = Repeat.Off,
    val volume: Int = 0, val volumeMax: Int = 1, val problem: String? = null,
)

enum class Act { Play, Pause, Next, Previous, Seek, Jump, Remove, Enqueue, Heart, Shuffle, Repeat, Volume, Open, Mix }

@Serializable
data class Order(
    val act: Act, val value: Long = 0, val page: String? = null, val index: Int = 0, val song: Song? = null,
)

@Serializable
data class Shelf(val id: String, val name: String, val note: String? = null, val cover: String? = null, val count: Int = 0)

@Serializable
data class Home(val playlists: List<Shelf> = emptyList(), val mixes: List<Shelf> = emptyList(), val favourites: Shelf? = null)

/** A queue on its way to another device. */
@Serializable data class Handed(val saved: SavedQueue, val playing: Boolean)
@Serializable data class PageAsk(val id: String, val from: Int = 0)
@Serializable data class SongPage(val id: String, val name: String = "", val songs: List<Song> = emptyList(), val total: Int = 0)
@Serializable data class Upcoming(val cursor: Int = 0, val items: List<QueueItem> = emptyList())
@Serializable data class Credentials(val address: String, val user: String, val password: String)
@Serializable data class PlaysHeard(val plays: List<PlayRecord>)
@Serializable data class CoverAsk(val id: String, val px: Int)
