package loom.data

import android.database.sqlite.SQLiteDatabase
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext
import loom.Engine
import loom.core.Came
import loom.core.Heard
import loom.core.Left
import loom.core.PlayRecord
import loom.core.ServerException
import loom.core.Song

data class Ranked(val id: String, val title: String, val subtitle: String?, val cover: String?, val plays: Int, val ms: Long)

data class Stats(
    val ms: Long = 0,
    val plays: Int = 0,
    val songs: List<Ranked> = emptyList(),
    val artists: List<Ranked> = emptyList(),
    val albums: List<Ranked> = emptyList(),
)

/** The listening history. Kept on the phone and passed on to the server when it can be reached. */
class Plays(private val graph: Engine) {
    private val sending = Mutex()
    private val copying = Mutex()
    private var unsaved = 0
    /** The account whose copy on the server has already been read. */
    private var readFor: String? = null
    private var askedFor: String? = null
    private var askedAt = 0L
    val changes = MutableStateFlow(0)

    /** Any listening counts towards the time; [complete] ones also count as a play. */
    fun record(account: Account, song: Song, startedAt: Long, listenedMs: Long, complete: Boolean, came: Came, left: Left, again: Int) {
        if (!song.music) return
        graph.scope.launch {
            withContext(Dispatchers.IO) {
                graph.database.writableDatabase.add(
                    account,
                    PlayRecord(
                        song.id, song.title, song.artist, song.artistId, song.album, song.albumId, song.coverArt, startedAt, listenedMs,
                        complete, song.duration * 1000L, came.ordinal, left.ordinal, again,
                    ),
                    if (complete) PENDING else SKIPPED, saved = 0,
                )
            }
            changes.value++
            if (complete) send()
            // A few at a time: the radio is already awake, and losing the last ones would not matter much.
            if (++unsaved >= SAVE_EVERY) copy()
        }
    }

    private fun SQLiteDatabase.add(account: Account, play: PlayRecord, sent: Int, saved: Int) = execSQL(
        "INSERT INTO play(account,song,title,artist,artistId,album,albumId,cover,started,listened,sent,length,came,ended,again,saved) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        arrayOf<Any?>(
            account.key, play.song, play.title, play.artist, play.artistId, play.album, play.albumId, play.cover, play.started,
            play.listened, sent, play.length, play.came, play.ended, play.again, saved,
        ),
    )

    /**
     * Keeps a copy of the history on the server, if it can hold one, and brings back what a previous phone left there.
     * The server knows nothing else about how a song was heard.
     */
    suspend fun copy() {
        val account = graph.accounts.current.value ?: return
        if (graph.watch || graph.network.link.value == Link.None || !copying.tryLock()) return
        try {
            val client = graph.accounts.client(account)
            var next = graph.files.read<Long>(account.key, "history-next") ?: 0L
            if (readFor != account.key) {
                val now = System.currentTimeMillis()
                if (askedFor == account.key && now - askedAt < ASK_AGAIN) return
                askedFor = account.key
                askedAt = now
                while (true) {
                    val page = client.savedPlays(next) ?: return
                    if (page.next < next) {
                        // The server lost its copy: everything goes up again.
                        withContext(Dispatchers.IO) {
                            graph.database.writableDatabase.execSQL("UPDATE play SET saved=0 WHERE account=?", arrayOf(account.key))
                        }
                        next = 0
                        continue
                    }
                    if (page.next == next) break
                    restore(account, page.plays)
                    next = page.next
                    graph.files.write(account.key, "history-next", next)
                }
                readFor = account.key
            }
            while (true) {
                val some = withContext(Dispatchers.IO) { unsaved(account) }
                if (some.isEmpty()) break
                val page = client.savePlays(some.map { it.second }) ?: return
                withContext(Dispatchers.IO) {
                    graph.database.writableDatabase.execSQL("UPDATE play SET saved=1 WHERE n IN (${some.joinToString(",") { "${it.first}" }})")
                }
                // Unless another phone added something in between, there is no need to read these back.
                if (page.next == next + page.added) next = page.next
                graph.files.write(account.key, "history-next", next)
            }
            unsaved = 0
        } catch (_: IOException) {
            // Next time.
            askedAt = 0
        } finally {
            copying.unlock()
        }
    }

    /** On the watch: gives what was heard there to [take], a few at a time, and keeps it if that fails. */
    suspend fun handOver(take: suspend (List<PlayRecord>) -> Boolean) {
        val account = graph.accounts.current.value ?: return
        if (!copying.tryLock()) return
        try {
            while (true) {
                val some = withContext(Dispatchers.IO) { unsaved(account) }
                if (some.isEmpty() || !take(some.map { it.second })) return
                withContext(Dispatchers.IO) {
                    graph.database.writableDatabase.execSQL("UPDATE play SET saved=1 WHERE n IN (${some.joinToString(",") { "${it.first}" }})")
                }
            }
        } finally {
            copying.unlock()
        }
    }

    /** On the phone: what was heard on the watch counts as if it had been heard here. */
    suspend fun receive(plays: List<PlayRecord>) {
        val account = graph.accounts.current.value ?: return
        restore(account, plays, sent = PENDING, saved = 0)
        send()
        copy()
    }

    private suspend fun restore(account: Account, plays: List<PlayRecord>, sent: Int = SENT, saved: Int = 1) {
        withContext(Dispatchers.IO) {
            graph.database.writableDatabase.transaction {
                val here = rows("SELECT started, title FROM play WHERE account=?", account.key) { it.getLong(0) to it.getString(1) }.toHashSet()
                for (play in plays) if (here.add(play.started to play.title)) add(account, play, if (play.done) sent else SKIPPED, saved)
            }
        }
        changes.value++
    }

    private fun unsaved(account: Account) = graph.database.readableDatabase.rows(
        """SELECT n, song, title, artist, artistId, album, albumId, cover, started, listened, sent, length, came, ended, again
           FROM play WHERE account=? AND saved=0 ORDER BY n LIMIT 200""", account.key,
    ) {
        it.getLong(0) to PlayRecord(
            it.getString(1), it.getString(2), it.getString(3), it.getString(4), it.getString(5), it.getString(6), it.getString(7),
            it.getLong(8), it.getLong(9), it.getInt(10) != SKIPPED, it.getLong(11), it.getInt(12), it.getInt(13), it.getInt(14),
        )
    }

    suspend fun send() {
        val account = graph.accounts.current.value ?: return
        if (graph.watch || graph.network.link.value == Link.None || !sending.tryLock()) return
        try {
            withContext(Dispatchers.IO) {
                val db = graph.database.writableDatabase
                val pending = db.rows(
                    "SELECT n, song, started FROM play WHERE account=? AND sent=$PENDING ORDER BY n LIMIT 200", account.key,
                ) { Triple(it.getLong(0), it.getString(1), it.getLong(2)) }
                for ((row, song, started) in pending) {
                    try {
                        graph.accounts.client(account).scrobble(Song(song), started, true)
                    } catch (error: ServerException) {
                        // A song the server no longer has would block the rest forever.
                        if (error.code != 70 && error.code != 10) throw error
                    }
                    db.execSQL("UPDATE play SET sent=$SENT WHERE n=?", arrayOf(row))
                }
            }
        } catch (_: IOException) {
            // Stays pending until the next song or the next time the app opens.
        } finally {
            sending.unlock()
        }
    }

    suspend fun lastHeard(account: Account, since: Long): Map<String, Long> = withContext(Dispatchers.IO) {
        graph.database.readableDatabase.rows(
            "SELECT song, MAX(started) FROM play WHERE account=? AND started>? AND sent<>$SKIPPED GROUP BY song", account.key, since,
        ) { it.getString(0) to it.getLong(1) }.toMap()
    }

    suspend fun between(account: Account, from: Long, until: Long): List<PlayRecord> = withContext(Dispatchers.IO) {
        graph.database.readableDatabase.rows(
            """SELECT song, title, artist, artistId, album, albumId, cover, started, listened, sent, length
               FROM play WHERE account=? AND started>=? AND started<? ORDER BY started""", account.key, from, until,
        ) {
            PlayRecord(
                it.getString(0), it.getString(1), it.getString(2), it.getString(3), it.getString(4), it.getString(5), it.getString(6),
                it.getLong(7), it.getLong(8), it.getInt(9) != SKIPPED, it.getLong(10),
            )
        }
    }

    /** Everything heard since then, with what was done with it. */
    suspend fun history(account: Account, since: Long): List<Heard> = withContext(Dispatchers.IO) {
        graph.database.readableDatabase.rows(
            "SELECT song, title, artist, started, listened, length, came, ended, again FROM play WHERE account=? AND started>?", account.key, since,
        ) {
            Heard(
                it.getString(0), it.getString(1), it.getString(2), it.getLong(3), it.getLong(4), it.getLong(5),
                Came.entries.getOrElse(it.getInt(6)) { Came.Next }, Left.entries.getOrElse(it.getInt(7)) { Left.Unknown }, it.getInt(8),
            )
        }
    }

    suspend fun stats(account: Account, since: Long): Stats = withContext(Dispatchers.IO) {
        val db = graph.database.readableDatabase
        fun top(id: String, title: String, subtitle: String, most: Int = 10) = db.rows(
            """SELECT $id, $title, $subtitle, cover, SUM(sent<>$SKIPPED) p, SUM(listened) ms FROM play
               WHERE account=? AND started>=? AND $id IS NOT NULL GROUP BY $id HAVING p>0 ORDER BY p DESC, ms DESC LIMIT $most""",
            account.key, since,
        ) { Ranked(it.getString(0), it.getString(1).orEmpty(), it.getString(2), it.getString(3), it.getInt(4), it.getLong(5)) }
        val (ms, count) = db.rows(
            "SELECT COALESCE(SUM(listened),0), COALESCE(SUM(sent<>$SKIPPED),0) FROM play WHERE account=? AND started>=?", account.key, since,
        ) { it.getLong(0) to it.getInt(1) }.single()
        // The parts of an album the server has split count as one.
        val albums = top("albumId", "album", "artist", 200).groupBy { graph.library.albumOf(it.id) }
            .map { (id, parts) -> parts[0].copy(id = id, plays = parts.sumOf { it.plays }, ms = parts.sumOf { it.ms }) }
            .sortedWith(compareByDescending<Ranked> { it.plays }.thenByDescending { it.ms }).take(10)
        Stats(ms, count, top("song", "title", "artist"), top("artistId", "artist", "NULL"), albums)
    }

    private companion object {
        const val PENDING = 0
        const val SENT = 1
        const val SKIPPED = 2
        const val SAVE_EVERY = 20
        const val ASK_AGAIN = 3_600_000L
    }
}
