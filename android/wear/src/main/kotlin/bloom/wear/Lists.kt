package bloom.wear

import bloom.Credentials
import bloom.Home
import bloom.PageAsk
import bloom.PlaysHeard
import bloom.Shelf
import bloom.SongPage
import bloom.Wire
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.flow
import okhttp3.HttpUrl.Companion.toHttpUrl

/** What there is to choose from: asked to the phone, or to the server without it, and remembered. */
class Lists(private val graph: Graph) {
    private val files get() = graph.files
    private val shown = MutableStateFlow<Home?>(null)
    private var homeAt = 0L
    private var accountAt = 0L

    val home: StateFlow<Home?> get() = shown

    suspend fun openHome() {
        if (shown.value == null) shown.value = files.read(KEY, "home")
        // Opening the app many times in a row does not need new lists each time.
        if (System.currentTimeMillis() - homeAt < 2 * 60_000) return
        val fresh = try {
            Wire.unpack<Home>(graph.phone.ask(Wire.HOME))
        } catch (_: IOException) {
            withoutPhone() ?: return
        }
        homeAt = System.currentTimeMillis()
        if (fresh == shown.value) return
        shown.value = fresh
        files.write(KEY, "home", fresh)
    }

    private suspend fun withoutPhone(): Home? {
        val account = graph.accounts.current.value ?: return null
        val lists = try {
            graph.accounts.client(account).playlists()
        } catch (_: IOException) {
            return null
        }
        val old = shown.value ?: Home()
        val places = old.playlists.withIndex().associate { it.value.id to it.index }
        return old.copy(
            playlists = lists.map { Shelf("playlist/${it.id}", it.name, cover = it.coverArt, count = it.songCount) }
                .sortedBy { places[it.id] ?: Int.MAX_VALUE },
            favourites = old.favourites ?: Shelf("favorites", "Favorites", cover = "art:favorites"),
        )
    }

    /** What was there last time, and then what there is now. */
    fun page(id: String): Flow<SongPage> = flow {
        val old = files.read<SongPage>(KEY, "page-$id")
        if (old != null) emit(old)
        try {
            val fresh = fresh(id) { if (old == null) emit(it) }
            if (fresh != old) {
                emit(fresh)
                files.write(KEY, "page-$id", fresh)
            }
        } catch (error: IOException) {
            if (old == null) throw error
        }
    }

    /** The whole list, to play it here. */
    suspend fun whole(id: String): SongPage {
        files.read<SongPage>(KEY, "page-$id")?.takeIf { it.songs.size >= it.total && it.songs.isNotEmpty() }?.let { return it }
        return fresh(id) { }.also { files.write(KEY, "page-$id", it) }
    }

    private suspend fun fresh(id: String, part: suspend (SongPage) -> Unit): SongPage {
        if (id.startsWith("ready/")) return files.read<List<SongPage>>(KEY, "ready")?.find { it.id == id }?.let(::here) ?: throw IOException("Nothing here")
        try {
            var page = Wire.unpack<SongPage>(graph.phone.ask(Wire.PAGE, Wire.pack(PageAsk(id))))
            while (page.songs.size < page.total) {
                part(page)
                val more = Wire.unpack<SongPage>(graph.phone.ask(Wire.PAGE, Wire.pack(PageAsk(id, page.songs.size)))).songs
                if (more.isEmpty()) break
                page = page.copy(songs = page.songs + more)
            }
            return page
        } catch (error: IOException) {
            val client = graph.accounts.current.value?.let(graph.accounts::client) ?: throw error
            return when {
                id.startsWith("playlist/") -> client.playlist(id.removePrefix("playlist/")).let { SongPage(id, it.name, it.entry, it.entry.size) }
                id == "favorites" -> client.starred().song.let { SongPage(id, "Favorites", it, it.size) }
                else -> throw error
            }
        }
    }

    private fun here(page: SongPage): SongPage {
        val songs = page.songs.filter(graph.audio::onPhone)
        return page.copy(songs = songs, total = songs.size)
    }

    /** Lists that can be heard with no connection at all. */
    suspend fun ready(): List<SongPage> = files.read<List<SongPage>>(KEY, "ready").orEmpty().map(::here).filter { it.songs.isNotEmpty() }

    suspend fun readReady(): List<SongPage> = Wire.unpack<List<SongPage>>(graph.phone.ask(Wire.READY)).also { files.write(KEY, "ready", it) }

    /** Uses the phone's account, and tells it what was heard here. */
    suspend fun sync() {
        val now = System.currentTimeMillis()
        try {
            if (graph.accounts.current.value == null || now - accountAt > 3_600_000) {
                val got = Wire.unpack<Credentials>(graph.phone.ask(Wire.ACCOUNT))
                accountAt = now
                val mine = graph.accounts.current.value
                if (got.user.isEmpty()) {
                    if (mine != null) leave()
                } else if (mine == null || mine.user != got.user || mine.address != got.address || graph.accounts.password(mine) != got.password) {
                    if (mine != null && (mine.user != got.user || mine.address != got.address)) leave()
                    graph.accounts.put(got.address.toHttpUrl(), got.user, got.password)
                }
            }
            graph.accounts.current.value?.let {
                graph.library.switchTo(it)
                graph.playback.switchTo(it)
            }
            graph.plays.handOver { plays ->
                graph.phone.ask(Wire.PLAYS, Wire.pack(PlaysHeard(plays)))
                true
            }
        } catch (_: IOException) {
            graph.accounts.current.value?.let(graph.playback::switchTo)
        }
    }

    /** The phone signed out or changed account: nothing of the old one stays. */
    private suspend fun leave() {
        val old = graph.accounts.current.value ?: return
        graph.playback.leave(old)
        graph.accounts.remove(old)
        files.forget(old.key)
        files.forget(KEY)
        graph.audio.clearCache()
        shown.value = null
        homeAt = 0
    }

    private companion object {
        const val KEY = "phone"
    }
}
