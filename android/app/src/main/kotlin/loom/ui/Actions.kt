package loom.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import java.io.IOException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import loom.Graph
import loom.core.Album
import loom.core.Artist
import loom.core.DownloadKey
import loom.core.PlayQueue
import loom.core.Playlist
import loom.core.Shuffle
import loom.core.Song
import loom.core.SubsonicClient.StarKind
import loom.core.ofAlbum
import loom.data.AddResult

class Message(val text: String, val action: String? = null, val run: () -> Unit = {})

/** What the buttons do. Shared by every screen so the same gesture always means the same. */
class Actions(val graph: Graph, val nav: Nav) {
    var message by mutableStateOf<Message?>(null)
    private val playback get() = graph.playback
    private val library get() = graph.library

    fun say(text: String, action: String? = null, run: () -> Unit = {}) {
        message = Message(text, action, run)
    }

    fun attempt(work: suspend () -> Unit) = graph.scope.launch {
        try {
            work()
        } catch (error: CancellationException) {
            throw error
        } catch (error: IOException) {
            say(error.friendly(graph.app))
        }
    }

    fun play(songs: List<Song>, at: Int, source: String?) = replacing { playback.playSongs(songs, at, source) }

    fun shuffle(songs: List<Song>, source: String?) = replacing { playback.shuffleSongs(songs, source) }

    /** Any songs of the library. Without connection, only those that can be heard. */
    fun shuffleLibrary() = attempt {
        val all = library.allSongs() ?: return@attempt say("Couldn't read your library")
        if (all.isEmpty()) return@attempt say("Your library is empty")
        val songs = if (graph.connected) all else withContext(Dispatchers.IO) { all.filter(graph.audio::onPhone) }
        if (songs.isEmpty()) return@attempt say("Nothing is downloaded to play offline")
        // The whole queue is saved each time it changes.
        shuffle(Shuffle.some(songs, MOST_SHUFFLED), "Library")
    }

    /** Losing songs picked by hand can be undone. */
    private fun replacing(start: () -> Unit) {
        val old = playback.snapshot()
        start()
        val lost = old.queue.pendingManual
        if (lost > 0) say("Queue replaced", "Undo") { playback.restore(old) }
    }

    fun changeQueue(done: String, change: (PlayQueue) -> PlayQueue) {
        val old = playback.snapshot()
        playback.edit(change)
        say(done, "Undo") { playback.restore(old) }
    }

    fun playNext(songs: List<Song>) = changeQueue(if (songs.size == 1) "Playing next" else "${songs.size} songs playing next") { it.playNext(songs) }

    fun addToQueue(songs: List<Song>) = changeQueue(if (songs.size == 1) "Added to queue" else "${songs.size} songs added to queue") { it.addToQueue(songs) }

    fun star(id: String, kind: StarKind) {
        val on = id !in library.starredIds.value
        attempt { library.setStarred(id, kind, on) }
    }

    fun withPlaylist(id: String, use: (List<Song>) -> Unit) = attempt {
        val songs = library.songsOf(id)
        if (songs.isEmpty()) say("This playlist is empty") else use(songs)
    }

    fun withAlbum(id: String, use: (List<Song>) -> Unit) = attempt { use(library.songsOfAlbum(id)) }

    fun playArtist(artist: Artist) = attempt {
        val songs = library.songsOf(artist)
        if (songs.isEmpty()) say("This artist has no songs") else play(songs, 0, artist.name)
    }

    fun startMix(artist: Artist) = attempt {
        val songs = library.mixOf(artist)
        if (songs.isEmpty()) say("No mix is available for this artist") else play(songs, 0, "${artist.name} mix")
    }

    fun findSongs() {
        nav.select(Tab.Search)
        nav.searchFocus++
    }

    fun moveIn(playlist: Playlist, index: Int, place: Int) = attempt { library.moveInPlaylist(playlist.id, index, place) }

    fun addTo(playlist: Playlist, songs: List<Song>, evenIfThere: Boolean = false) {
        attempt {
            when (val result = library.addToPlaylist(playlist.id, songs, evenIfThere)) {
                AddResult.Added -> say("Added to ${playlist.name}")
                is AddResult.Duplicates -> {
                    val fresh = songs - result.songs.toSet()
                    if (fresh.isNotEmpty()) library.addToPlaylist(playlist.id, fresh, evenIfThere = true)
                    val text = if (songs.size == 1) "Already in ${playlist.name}" else "${result.songs.size} already in ${playlist.name}"
                    say(text, "Add anyway") { addTo(playlist, result.songs, evenIfThere = true) }
                }
            }
        }
    }

    fun removeFrom(playlist: Playlist, song: Song, index: Int) = attempt {
        library.removeFromPlaylist(playlist.id, song, index)
        // The server only appends, so undoing puts the song back at the end.
        say("Removed from ${playlist.name}", "Undo") { addTo(playlist, listOf(song), evenIfThere = true) }
    }

    fun download(playlist: Playlist) = attempt {
        val full = if (playlist.entry.isNotEmpty()) playlist else playlist.copy(entry = library.songsOf(playlist.id))
        if (full.entry.isEmpty()) return@attempt say("This playlist is empty")
        graph.downloads.add(full)
        sayDownloading(playlist.name)
    }

    fun download(album: Album) = attempt {
        val whole = library.keepAlbum(album.id)
        if (whole.song.isEmpty()) return@attempt say("This album is empty")
        graph.downloads.add(whole)
        sayDownloading(whole.name)
    }

    private fun sayDownloading(name: String) {
        val waiting = graph.network.link.value == loom.data.Link.Metered && !graph.settings.downloadOnMobile.value
        say(if (waiting) "$name will download on Wi-Fi" else "Downloading $name")
    }

    fun removeDownload(playlist: Playlist) = attempt {
        graph.downloads.remove(DownloadKey.playlist(playlist.id))
        say("Download removed", "Undo") { download(playlist) }
    }

    fun removeDownload(album: Album) = attempt {
        graph.downloads.current.value.lists.keys.ofAlbum(library.idsOf(album)).forEach { graph.downloads.remove(it) }
        say("Download removed", "Undo") { download(album) }
    }
}

private const val MOST_SHUFFLED = 500

val LocalActions = staticCompositionLocalOf<Actions> { error("No actions") }
