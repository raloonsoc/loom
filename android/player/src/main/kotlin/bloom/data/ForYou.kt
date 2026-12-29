package bloom.data

import bloom.Engine
import bloom.core.Mix
import bloom.core.Song
import bloom.core.Taste
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeParseException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable

/** What is suggested, in the order it is shown. [ready] is false until the first answer. */
data class Suggestions(val mixes: List<Mix> = emptyList(), val ready: Boolean = false)

/**
 * The lists of the For you page. They are made on the phone from the library, once a day before anyone
 * wakes up as far as the date goes.
 */
class ForYou(private val graph: Engine) {
    @Serializable private class Daily(val day: Long = 0, val mixes: List<Mix> = emptyList())

    private val shown = MutableStateFlow(Suggestions())
    private val rejected = MutableStateFlow<List<Song>>(emptyList())
    private val turn = Mutex()
    private var openFor: String? = null
    private var daily = Daily()

    val suggestions: StateFlow<Suggestions> get() = shown
    /** Songs someone said they are not interested in. */
    val hidden: StateFlow<List<Song>> get() = rejected

    /** Shows what there is and makes today's lists if they are missing. */
    suspend fun open() {
        val account = graph.accounts.current.value ?: return
        turn.withLock {
            if (openFor != account.key) {
                shown.value = Suggestions()
                rejected.value = graph.files.read(account.key, "hidden") ?: emptyList()
                daily = graph.files.read(account.key, "daily") ?: Daily()
                openFor = account.key
                if (daily.mixes.isNotEmpty()) show()
            }
            val day = today().toEpochDay()
            if (daily.day != day) {
                val taste = taste(account)
                if (taste != null) {
                    daily = Daily(day, withContext(Dispatchers.Default) { lists(taste, day) })
                    graph.files.write(account.key, "daily", daily)
                }
            }
            show()
        }
    }

    private fun show() {
        // Hidden songs stay in the saved lists, so that undoing it puts them back in their place.
        val out = rejected.value.mapTo(HashSet()) { it.id }
        shown.value = Suggestions(daily.mixes.map { mix -> mix.copy(songs = mix.songs.filter { it.id !in out }) }, ready = true)
    }

    private suspend fun taste(account: Account): Taste? {
        graph.library.switchTo(account)
        graph.library.openCatalog()
        val catalog = graph.library.searchable.value?.catalog?.takeIf { it.songs.isNotEmpty() } ?: return null
        val now = System.currentTimeMillis()
        val history = graph.plays.history(account, now - 400L * 24 * 3_600_000)
        val stars = graph.library.starredIds.value
        val hidden = rejected.value.mapTo(HashSet()) { it.id }
        return withContext(Dispatchers.Default) { Taste(history, catalog.songs, stars, hidden, now) }
    }

    private fun lists(taste: Taste, day: Long): List<Mix> {
        val artists = graph.library.searchable.value?.catalog?.artists.orEmpty()
        return taste.mixes(day, Taste.pictures(artists)) + listOf(
            Mix(REPEAT, "On repeat", "What you play most", songs = taste.onRepeat()),
            Mix(FORGOTTEN, "Forgotten", "Not played in a while", songs = taste.forgotten(day, ::starredAt)),
        )
    }

    private fun starredAt(song: Song): Long? = try {
        song.starred?.let { Instant.parse(it).toEpochMilli() }
    } catch (_: DateTimeParseException) {
        null
    }

    /** [song] leaves the lists at once and is not suggested until this is undone. */
    fun hide(song: Song, on: Boolean) {
        val account = graph.accounts.current.value ?: return
        rejected.update { all -> all.filter { it.id != song.id }.let { if (on) listOf(song) + it else it } }
        graph.scope.launch {
            turn.withLock {
                if (openFor != account.key) return@withLock
                graph.files.write(account.key, "hidden", rejected.value)
                show()
            }
        }
    }

    /** A new day starts at four in the morning, not in the middle of a night out. */
    private fun today(): LocalDate = LocalDateTime.now().minusHours(4).toLocalDate()

    companion object {
        const val REPEAT = "repeat"
        const val FORGOTTEN = "forgotten"
    }
}
