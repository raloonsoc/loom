package loom.ui

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import loom.R
import loom.core.Album
import loom.core.AlbumSource
import loom.core.LibrarySection
import loom.core.Playlist
import loom.core.Show
import loom.core.Song

enum class Tab(val label: String, val icon: Int) {
    Home("Listen now", R.drawable.ic_home_01),
    Library("Library", R.drawable.ic_disc_3),
    Playlists("Playlists", R.drawable.ic_playlist_01),
    Search("Search", R.drawable.ic_search_01),
}

sealed interface Route {
    val key: String get() = toString()
    /** Whether something of the page is also behind the clock. */
    val full: Boolean get() = when (this) {
        is AlbumPage, is ArtistPage, is TopSongs, is PlaylistPage, is PlaylistEdit, is MixPage, Favorites -> true
        else -> false
    }

    data object Home : Route
    data object Library : Route
    data object Playlists : Route
    data class Albums(val source: AlbumSource) : Route
    data class Folder(val id: String, val name: String) : Route
    data class ShowPage(val show: Show) : Route
    data object Favorites : Route
    data class MixPage(val id: String) : Route
    data object NotInterested : Route
    data object Search : Route
    data class PlaylistPage(val id: String, val name: String) : Route
    /** The same songs, to move and remove them. */
    data class PlaylistEdit(val id: String, val name: String) : Route
    data class AlbumPage(val id: String) : Route
    data class ArtistPage(val id: String) : Route
    data class TopSongs(val artist: String) : Route
    data class Singles(val artist: String) : Route
    data object Settings : Route
    data object Downloads : Route
    data object Statistics : Route
    data object AddAccount : Route
}

enum class PlayerPage { Cover, Lyrics, Queue }

/** What a bottom sheet or dialog is about. */
sealed interface Sheet {
    data class OfSong(val song: Song, val playlist: Playlist? = null, val index: Int = -1) : Sheet
    data class OfPlaylist(val playlist: Playlist) : Sheet
    data class OfAlbum(val album: Album) : Sheet
    data class AddTo(val songs: List<Song>) : Sheet
    data class NameList(val playlist: Playlist? = null, val songs: List<Song> = emptyList(), val name: String = "") : Sheet
    data object Order : Sheet
    data class DeleteList(val playlist: Playlist) : Sheet
}

class Nav {
    var tab by mutableStateOf(Tab.Home)
        private set
    private val stacks = mapOf(
        Tab.Home to mutableStateListOf<Route>(Route.Home),
        Tab.Library to mutableStateListOf<Route>(Route.Library),
        Tab.Playlists to mutableStateListOf<Route>(Route.Playlists),
        Tab.Search to mutableStateListOf<Route>(Route.Search),
    )
    /** What Library shows, also when coming back to it. */
    var section by mutableStateOf(LibrarySection.Albums)
    var player by mutableStateOf<PlayerPage?>(null)
    var sheet by mutableStateOf<Sheet?>(null)
    /** The summary of the year is being shown. */
    var recap by mutableStateOf(false)
    /** The playlists are being put in order by hand. */
    var arranging by mutableStateOf(false)
    /** Changes when the search tab is asked for again, to focus its field. */
    var searchFocus by mutableStateOf(0)

    /** What is being searched inside each open page, by its tab and how deep it is. It goes away with the page. */
    val searches = mutableStateMapOf<Pair<Tab, Int>, String>()
    val place get() = tab to stack.size

    val stack: List<Route> get() = stacks.getValue(tab)
    val route get() = stack.last()
    val canGoBack get() = stack.size > 1 || tab != Tab.Home

    fun open(route: Route) {
        player = null
        sheet = null
        arranging = false
        if (this.route != route) stacks.getValue(tab).add(route)
    }

    fun select(tab: Tab) {
        arranging = false
        if (this.tab == tab) {
            stacks.getValue(tab).run { if (size > 1) removeRange(1, size) else if (tab == Tab.Search) searchFocus++ }
            forgetSearches()
        }
        this.tab = tab
    }

    fun back() {
        if (stack.size > 1) stacks.getValue(tab).run { removeAt(lastIndex) } else tab = Tab.Home
        forgetSearches()
    }

    private fun forgetSearches() = searches.keys.toList().forEach { if (it.second > stacks.getValue(it.first).size) searches -= it }

    fun reset() {
        stacks.values.forEach { it.removeRange(1, it.size) }
        searches.clear()
        tab = Tab.Home
        section = LibrarySection.Albums
        player = null
        sheet = null
        recap = false
        arranging = false
    }
}
