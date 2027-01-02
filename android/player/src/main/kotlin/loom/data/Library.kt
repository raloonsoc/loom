package loom.data

import java.io.IOException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import loom.Engine
import loom.core.Album
import loom.core.AlbumList
import loom.core.AlbumSource
import loom.core.Artist
import loom.core.ArtistInfo
import loom.core.Catalog
import loom.core.CatalogIndex
import loom.core.DownloadKey
import loom.core.Episode
import loom.core.FolderContents
import loom.core.Found
import loom.core.Genre
import loom.core.LibrarySection
import loom.core.Lyrics
import loom.core.Playlist
import loom.core.PlaylistOrder
import loom.core.SearchResult
import loom.core.ServerException
import loom.core.Show
import loom.core.Song
import loom.core.SubsonicClient
import loom.core.SubsonicClient.StarKind
import loom.core.joined
import loom.core.moved
import loom.core.newestFirst
import loom.core.wholeAlbum

/** [error] can come with data: what is shown is then the last known answer. */
data class Loaded<T>(val data: T? = null, val error: IOException? = null, val loading: Boolean = true)

sealed interface AddResult {
    data object Added : AddResult
    data class Duplicates(val songs: List<Song>) : AddResult
}

class Library(private val graph: Engine) {
    private val files get() = graph.files
    private val account get() = graph.accounts.current.value ?: throw IOException("No account")
    private fun client(): SubsonicClient = graph.accounts.client(account)

    private val lists = MutableStateFlow<Loaded<List<Playlist>>>(Loaded())
    private val stars = MutableStateFlow<Set<String>>(emptySet())
    private val coverSupport = MutableStateFlow(false)
    private val mixSupport = MutableStateFlow(false)
    private val found = MutableStateFlow<Set<LibrarySection>>(emptySet())
    private val order = MutableStateFlow(PlaylistOrder())
    private var listsFor: String? = null
    private val catalog = MutableStateFlow<CatalogIndex?>(null)
    private val catalogTurn = Mutex()
    private var catalogReadAt = 0L
    private val feeds = HashMap<AlbumSource, AlbumFeed>()
    private var open: Pair<String, OpenPlaylists>? = null
    /** For each album the server has split, the ids of all its parts. */
    private val albumParts = MutableStateFlow<Map<String, List<String>>>(emptyMap())

    val playlists: StateFlow<Loaded<List<Playlist>>> get() = lists
    val playlistOrder: StateFlow<PlaylistOrder> get() = order
    /** Ids of favourite songs, albums and artists together. */
    val starredIds: StateFlow<Set<String>> get() = stars
    val canChangeCovers: StateFlow<Boolean> get() = coverSupport
    /** Whether the server can join songs like a DJ. */
    val canMix: StateFlow<Boolean> get() = mixSupport
    /** Which of the [LibrarySection.optional] ones the server has. */
    val sections: StateFlow<Set<LibrarySection>> get() = found
    /** Null until [openCatalog] has read it. */
    val searchable: StateFlow<CatalogIndex?> get() = catalog

    fun switchTo(account: Account) {
        if (listsFor == account.key) return
        listsFor = account.key
        stars.value = emptySet()
        coverSupport.value = false
        mixSupport.value = files.readNow(account.key, MIX_SUPPORT, kotlinx.serialization.serializer<Boolean>()) == true
        found.value = files.readNow(account.key, "sections", kotlinx.serialization.serializer<Set<LibrarySection>>()).orEmpty()
        catalog.value = null
        catalogReadAt = 0
        feeds.clear()
        albumParts.value = files.readNow(account.key, "albumParts", PARTS).orEmpty()
        // Small files, read now so the first frame already has the playlists.
        order.value = files.readNow(account.key, "order", kotlinx.serialization.serializer()) ?: PlaylistOrder()
        lists.value = Loaded(files.readNow(account.key, "playlists", LISTS)?.let(order.value::arrange))
        graph.scope.launch {
            files.read<Set<String>>(account.key, "stars")?.let { stars.value = it }
            refresh()
        }
    }

    suspend fun refresh() {
        val account = account
        lists.update { it.copy(loading = true) }
        try {
            val fresh = graph.accounts.client(account).playlists()
            if (account.key != listsFor) return
            lists.value = Loaded(order.value.arrange(fresh), loading = false)
            files.write(account.key, "playlists", fresh)
        } catch (error: IOException) {
            lists.update { it.copy(error = error, loading = false) }
            return
        }
        try {
            if (!coverSupport.value) coverSupport.value = graph.accounts.client(account).canChangeCovers()
            if (!mixSupport.value && graph.accounts.client(account).canMix()) {
                mixSupport.value = true
                files.write(account.key, MIX_SUPPORT, true)
            }
            keepStars(graph.accounts.client(account).starred())
            if (!graph.watch) findSections(account)
        } catch (_: IOException) {
            // Neither is needed to use the app; the next refresh tries again.
        }
    }

    private suspend fun findSections(account: Account) {
        val client = graph.accounts.client(account)
        val more = (LibrarySection.optional - found.value).filter { client.has(it) }
        if (more.isEmpty() || account.key != listsFor) return
        found.update { it + more }
        files.write(account.key, "sections", found.value)
    }

    fun setOrder(new: PlaylistOrder) {
        order.value = new
        lists.update { it.copy(data = it.data?.let(new::arrange)) }
        val key = account.key
        graph.scope.launch { files.write(key, "order", new) }
    }

    private inline fun <reified T : Any> remembered(
        name: String, others: List<String> = emptyList(), crossinline load: suspend SubsonicClient.() -> T,
    ): Flow<Loaded<T>> = flow {
        val account = account
        val old = (listOf(name) + others).firstNotNullOfOrNull { files.read<T>(account.key, it) }
        if (old != null) emit(Loaded(old))
        try {
            val fresh = graph.accounts.client(account).load()
            emit(Loaded(fresh, loading = false))
            if (fresh != old) files.write(account.key, name, fresh)
        } catch (error: IOException) {
            emit(Loaded(old, error, loading = false))
        }
    }

    private val opened: OpenPlaylists
        get() {
            val account = account
            open?.let { (key, lists) -> if (key == account.key) return lists }
            val lists = OpenPlaylists({ files.read(account.key, "playlist-$it") }, { files.write(account.key, "playlist-${it.id}", it) }) {
                graph.accounts.client(account).playlist(it)
            }
            open = account.key to lists
            return lists
        }

    fun playlist(id: String): Flow<Loaded<Playlist>> = opened.open(id)

    fun album(id: String): Flow<Loaded<Album>> = remembered(albumFile(id), otherFiles(id)) { whole(id) }

    private fun albumFile(id: String) = "album-$id"

    /** It may have been saved by another of its parts. */
    private fun otherFiles(id: String) = albumParts.value[id].orEmpty().map(::albumFile)

    fun artists(): Flow<Loaded<List<Artist>>> = remembered("artists") { artists() }

    fun genres(): Flow<Loaded<List<Genre>>> = remembered("genres") { genres() }

    /** What is in a folder, or in all of them without an [id]. */
    fun folder(id: String?): Flow<Loaded<FolderContents>> = remembered(if (id == null) "folders" else "folder-$id") { if (id == null) folderIndex() else folder(id) }

    fun stations(): Flow<Loaded<List<Song>>> = remembered("stations") { stations() }

    fun shows(): Flow<Loaded<List<Show>>> = remembered("shows") { shows() }

    fun newestEpisodes(): Flow<Loaded<List<Episode>>> = remembered("episodes") { newestEpisodes(NEW_EPISODES) }

    fun episodes(show: String): Flow<Loaded<List<Episode>>> = remembered("show-$show") { episodes(show) }

    fun artist(id: String): Flow<Loaded<Artist>> = remembered("artist-$id") { artist(id) }
        .map { it.copy(data = it.data?.run { copy(album = joinParts(album)) }) }

    /** The id an album is shown with, which is the same for all its parts. */
    fun albumOf(id: String): String = albumParts.value[id]?.first() ?: id

    /** All the ids of an album, also when only one of its parts is at hand. */
    fun idsOf(album: Album): List<String> = (album.ids + albumParts.value[album.id].orEmpty()).distinct()

    private suspend fun SubsonicClient.whole(id: String): Album = coroutineScope {
        val pages = albumParts.value[id].orEmpty().filter { it != id }.map { part ->
            async {
                try {
                    album(part)
                } catch (_: ServerException) {
                    null // It is no longer there.
                }
            }
        }
        wholeAlbum(listOf(album(id)) + pages.awaitAll().filterNotNull())
    }

    /** Puts split albums together, and remembers their parts for when they are opened. */
    private fun joinParts(albums: List<Album>): List<Album> = albums.joined().also { joined ->
        val known = albumParts.value
        // What is known from the whole library is never cut down to the parts of a shorter list.
        val new = joined.filter { it.parts.size > 1 && it.parts.any { id -> known[id]?.containsAll(it.parts) != true } }
        if (new.isNotEmpty()) albumParts.update { old ->
            old + new.flatMap { album ->
                val all = (album.parts + album.parts.flatMap { old[it].orEmpty() }).distinct()
                all.map { it to all }
            }
        }
    }

    fun topSongs(artist: Artist): Flow<Loaded<List<Song>>> = remembered("top-${artist.id}") { topSongs(artist.name, TOP_SONGS) }

    fun artistInfo(id: String): Flow<Loaded<ArtistInfo>> = remembered("info-$id") { artistInfo(id) }

    suspend fun mixOf(artist: Artist): List<Song> = client().mixOfArtist(artist.id, MIX_SIZE)

    /** The songs of an artist: the most heard or, if the server does not know them, all from the newest album. */
    suspend fun songsOf(artist: Artist): List<Song> = coroutineScope {
        val client = client()
        client.topSongs(artist.name, TOP_SONGS).ifEmpty {
            val whole = client.artist(artist.id)
            whole.copy(album = joinParts(whole.album)).newestFirst.map { async { client.whole(it.id).song } }.awaitAll().flatten()
        }
    }

    private suspend fun SubsonicClient.allAlbums(): List<Album> = buildList {
        var next: Int? = 0
        while (next != null) {
            val page = albumPage(AlbumSource.Sorted(AlbumList.Name), 500, next)
            addAll(page.albums)
            next = page.next
        }
    }

    /** The first albums of a list. */
    suspend fun albums(account: Account, list: AlbumList, size: Int): List<Album> = joinParts(graph.accounts.client(account).albumPage(AlbumSource.Sorted(list), size).albums)

    fun feed(source: AlbumSource): AlbumFeed = feeds.getOrPut(source) {
        val account = account
        val client = graph.accounts.client(account)
        AlbumFeed(::joinParts, { files.read(account.key, source.key) }, { files.write(account.key, source.key, it) }) { client.albumPage(source, 100, it) }
    }

    fun favourites(): Flow<Loaded<SearchResult>> = remembered("favourites") { starred().also { keepStars(it) } }
        .map { it.copy(data = it.data?.run { copy(album = joinParts(album)) }) }

    suspend fun knownPlaylist(id: String): Playlist? = files.read(account.key, "playlist-$id")

    /** The current songs of a playlist, from the server if it answers. */
    suspend fun songsOf(id: String): List<Song> = try {
        opened.refresh(id)
        opened.songs(id).orEmpty()
    } catch (error: IOException) {
        knownPlaylist(id)?.entry ?: throw error
    }

    suspend fun knownAlbum(id: String): Album? =
        (listOf(albumFile(id)) + otherFiles(id)).firstNotNullOfOrNull { files.read<Album>(account.key, it) }

    /** The current album, from the server if it answers. */
    private suspend fun wholeOrKnown(id: String): Album = try {
        client().whole(id)
    } catch (error: IOException) {
        knownAlbum(id) ?: throw error
    }

    suspend fun songsOfAlbum(id: String): List<Song> = wholeOrKnown(id).song

    /** The whole album, saved by its own id to open it without a connection. */
    suspend fun keepAlbum(id: String): Album {
        val account = account
        return wholeOrKnown(id).also { files.write(account.key, albumFile(it.id), it) }
    }

    /** Gets the library ready to be searched on the phone, and reads it again if it is older than [lasts]. */
    suspend fun openCatalog(lasts: Long = if (graph.network.link.value == Link.Metered) 6 * HOUR else HOUR / 6) = catalogTurn.withLock {
        val account = account
        val saved = if (catalog.value == null) files.read<Catalog>(account.key, "catalog") else null
        if (saved != null) show(account, saved)
        val age = System.currentTimeMillis() - catalogReadAt
        if (age in 0..lasts) return@withLock
        try {
            val client = graph.accounts.client(account)
            val fresh = Catalog(client.allSongs(MOST_SONGS), client.allAlbums(), client.artists(), System.currentTimeMillis())
            show(account, fresh)
            files.write(account.key, "catalog", fresh)
        } catch (_: IOException) {
            // What was saved is still good; the next time the search opens it tries again.
        }
    }

    /** What was kept is good enough. Null if there is nothing yet and the server does not answer. */
    suspend fun allSongs(): List<Song>? {
        if (catalog.value == null) openCatalog()
        return catalog.value?.catalog?.songs
    }

    private suspend fun show(account: Account, new: Catalog) {
        val index = withContext(Dispatchers.Default) { CatalogIndex(new) }
        if (account.key != listsFor) return
        catalogReadAt = new.readAt
        if (index.parts != albumParts.value) {
            albumParts.value = index.parts
            files.write(account.key, "albumParts", index.parts)
        }
        catalog.value = index
    }

    suspend fun search(query: String): SearchResult = client().search(query).also { joinParts(it.album) }

    /** One complete answer, for places that can't show it growing. The server only gets a moment to add to it. */
    suspend fun searchOnce(query: String): Found {
        graph.scope.launch { openCatalog() }
        withTimeoutOrNull(PATIENCE) { catalog.first { it != null } }
        val index = catalog.value
        val here = withContext(Dispatchers.Default) { index?.find(query) } ?: Found()
        val more = try {
            withTimeoutOrNull(PATIENCE) { search(query) }
        } catch (error: IOException) {
            if (index == null) throw error
            null
        } ?: return here
        return index?.add(here, more) ?: here.plus(more)
    }

    suspend fun createPlaylist(name: String, songs: List<Song> = emptyList()) {
        client().createPlaylist(name, songs.map { it.id })
        refresh()
    }

    suspend fun renamePlaylist(id: String, name: String) {
        client().renamePlaylist(id, name)
        refresh()
    }

    suspend fun deletePlaylist(id: String) {
        client().deletePlaylist(id)
        graph.downloads.remove(DownloadKey.playlist(id))
        files.drop(account.key, "playlist-$id")
        opened.forget(id)
        lists.update { it.copy(data = it.data?.filterNot { list -> list.id == id }) }
        refresh()
    }

    suspend fun addToPlaylist(id: String, songs: List<Song>, evenIfThere: Boolean = false): AddResult {
        if (!evenIfThere) {
            val there = client().playlist(id).entry.mapTo(HashSet()) { it.id }
            val repeated = songs.filter { it.id in there }
            if (repeated.isNotEmpty()) return AddResult.Duplicates(repeated)
        }
        change(id, { it + songs }) { addToPlaylist(id, songs.map { it.id }) }
        return AddResult.Added
    }

    suspend fun removeFromPlaylist(id: String, song: Song, index: Int) {
        change(id, { all -> if (all.getOrNull(index)?.id == song.id) all.filterIndexed { i, _ -> i != index } else all }) { removeFromPlaylist(id, song.id, index) }
    }

    /** Moves the song at [index] to [place]. */
    suspend fun moveInPlaylist(id: String, index: Int, place: Int) {
        val seen = opened.songs(id)?.map { it.id } ?: return
        if (index != place) change(id, { it.moved(index, place) }) { moveInPlaylist(id, seen, index, place) }
    }

    private suspend fun change(id: String, edit: (List<Song>) -> List<Song>, tell: suspend SubsonicClient.() -> Unit) {
        val lists = opened
        val client = client()
        try {
            lists.change(id, edit) { client.tell() }
        } finally {
            graph.scope.launch {
                lists.known(id)?.let { graph.downloads.playlistChanged(it) }
                refresh()
            }
        }
    }

    suspend fun setCover(id: String, image: ByteArray?) {
        client().setPlaylistCover(id, image)
        refresh()
    }

    suspend fun setStarred(id: String, kind: StarKind, on: Boolean) {
        stars.update { if (on) it + id else it - id }
        try {
            client().setStarred(id, kind, on)
            files.write(account.key, "stars", stars.value)
        } catch (error: Exception) {
            stars.update { if (on) it - id else it + id }
            if (error is CancellationException) throw error
            throw error as? IOException ?: IOException(error)
        }
    }

    /** A heart another device has already told the server about. */
    fun starChanged(id: String, on: Boolean) = stars.update { if (on) it + id else it - id }

    private suspend fun keepStars(found: SearchResult) {
        val ids = (found.song.map { it.id } + found.album.map { it.id } + found.artist.map { it.id }).toSet()
        stars.value = ids
        files.write(account.key, "stars", ids)
    }

    /** Lyrics on the phone, without asking the server. */
    suspend fun savedLyrics(song: Song): Lyrics? = if (!song.music) null else files.read<Lyrics>(account.key, "lyrics-${song.id}")

    /**
     * Only a definite answer is remembered, so a failed request is tried again next time.
     * Lyrics without the time of each word are asked for again now and then: the server may have found it since.
     */
    suspend fun lyrics(song: Song): Lyrics? {
        if (!song.music) return null
        val key = account.key
        val name = "lyrics-${song.id}"
        val saved = files.read<Lyrics>(key, name)
        if (saved != null && (saved.hasWords || graph.network.link.value == Link.None || files.age(key, name) < LYRICS_AGE)) return saved
        val found = try {
            graph.accounts.client(account).lyrics(song)
        } catch (error: IOException) {
            return saved ?: throw error
        }
        val best = if (found == null || found.isEmpty) saved ?: found else found
        if (best != null) files.write(key, name, best)
        return best
    }

    private companion object {
        const val HOUR = 3_600_000L
        const val PATIENCE = 4_000L
        const val LYRICS_AGE = 6 * HOUR
        const val MOST_SONGS = 30_000
        const val NEW_EPISODES = 10
        const val TOP_SONGS = 50
        const val MIX_SIZE = 50
        // Not "canMix": older versions saved a yes there for servers that cannot.
        const val MIX_SUPPORT = "mixSupport"
        val PARTS = kotlinx.serialization.serializer<Map<String, List<String>>>()
        val LISTS = kotlinx.serialization.serializer<List<Playlist>>()
    }
}
