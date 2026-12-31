package loom.playback

import android.net.Uri
import android.os.Bundle
import androidx.annotation.DrawableRes
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.CommandButton
import androidx.media3.session.MediaConstants
import androidx.media3.session.SessionCommand
import java.io.IOException
import java.text.Normalizer
import java.util.Locale
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.transformWhile
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.Found
import loom.core.Mix
import loom.core.Playlist
import loom.core.SearchIndex
import loom.core.Song
import loom.core.everyone
import loom.data.CoverProvider
import loom.data.ForYou
import loom.data.Loaded
import loom.ui.mixPicture

/** What the car shows to choose from. The car draws it; this only says what there is. */
@OptIn(UnstableApi::class)
class CarMenu(private val graph: Graph, private val onChanged: (String) -> Unit) {
    class Choice(val songs: List<Song>, val start: Int, val source: String?, val shuffle: Boolean)

    /** A page of songs: a playlist, an album or the favourites. */
    class Page(val name: String?, val songs: List<Song>)

    /** The account may not be open yet if the car started the app. */
    private fun library() = graph.library.also { it.switchTo(graph.accounts.current.value ?: throw IOException("No account")) }

    val root = folder("root", "Loom")
    private val shuffleIcon = icon(R.drawable.car_shuffle)

    /** Beside each song, in the cars that have room for it. They need the address of the picture, and stop without it. */
    val queueButton = CommandButton.Builder(CommandButton.ICON_QUEUE_ADD).setDisplayName("Add to queue")
        .setIconUri(icon(R.drawable.ic_queue_01)).setSessionCommand(QUEUE).build()

    suspend fun children(id: String): List<MediaItem>? {
        val part = id.takeIf { it.startsWith(PART) }?.removePrefix(PART)?.split('|', limit = 2)
            ?: return all(id)?.let { fitting(id, it, 0) }
        val from = part[0].toIntOrNull() ?: return null
        return all(part[1])?.filter { it.mediaMetadata.artworkUri != shuffleIcon }?.let { fitting(part[1], it, from) }
    }

    /** The car gets only so much at once and drops the rest without saying, so the last row leads to what is missing. */
    private fun fitting(id: String, all: List<MediaItem>, from: Int): List<MediaItem> {
        var room = MOST_SENT
        val left = all.drop(from)
        if (left.isEmpty()) return emptyList()
        val sent = left.takeWhile { item -> room -= weight(item); room >= 0 }.ifEmpty { left.take(1) }
        if (sent.size == left.size) return left
        // The first row may be the one that shuffles, which is not a song.
        val songs = all.last().mediaMetadata.isPlayable == true
        val upTo = from + sent.size - (if (all.first().mediaMetadata.artworkUri == shuffleIcon) 1 else 0)
        return sent + folder("$PART$upTo|$id", if (songs) "More songs" else "More playlists", "%,d more".format(Locale.US, left.size - sent.size))
    }

    /** About how many bytes a row takes on its way to the car: two for each letter, one for those of the address. */
    private fun weight(item: MediaItem) = item.mediaMetadata.run {
        (if (isPlayable == true) SONG_WEIGHT else FOLDER_WEIGHT) + 2 * (item.mediaId.length + (title?.length ?: 0) + (subtitle?.length ?: 0)) + artworkUri.toString().length
    }

    private suspend fun all(id: String): List<MediaItem>? {
        val library = library()
        return when {
            id == "root" -> listOf(
                folder(PLAYLISTS, "Playlists", icon = R.drawable.ic_playlist_01, grid = true),
                folder(FOR_YOU, "For you", icon = R.drawable.ic_disc_3, grid = true),
                folder(FAVORITES, "Favorites", icon = R.drawable.ic_favourite),
            )
            id == PLAYLISTS -> playlists().map { folder("$PLAYLIST${it.id}", it.name, count(it.songCount, "song"), it.coverArt) }
            id == FOR_YOU -> mixes().filter { it.songs.isNotEmpty() }.map { folder("$MIX${it.id}", it.name, it.note, it.cover, mixPicture(it.id)) }
            id.startsWith(ARTIST) -> latest(id, library.artist(id.removePrefix(ARTIST))).album.map(::album)
            else -> page(id)?.let { songs(id, it) }
        }
    }

    /** What to play when [id] is tapped. */
    suspend fun choice(id: String): Choice? {
        if (id.startsWith(SHUFFLE)) return page(id.removePrefix(SHUFFLE))?.let { Choice(it.songs, 0, it.name, true) }
        val parts = id.split('|', limit = 4)
        if (parts.size != 4 || parts[0] != "song") return null
        val page = page(parts[2]) ?: return null
        if (parts[2].startsWith(SEARCH)) {
            val song = page.songs.find { it.id == parts[3] } ?: return null
            return Choice(page.songs, page.songs.indexOf(song), page.name, false)
        }
        // The list may have changed since the car read it.
        val at = parts[1].toIntOrNull()?.takeIf { page.songs.getOrNull(it)?.id == parts[3] } ?: page.songs.indexOfFirst { it.id == parts[3] }
        return if (at < 0) null else Choice(page.songs, at, page.name, false)
    }

    suspend fun page(id: String): Page? {
        val library = library()
        return when {
            id == FAVORITES -> Page("Favorites", latest(id, library.favourites()).song)
            id.startsWith(PLAYLIST) -> latest(id, library.playlist(id.removePrefix(PLAYLIST))).let { list ->
                Page(library.playlists.value.data?.find { it.id == list.id }?.name ?: list.name, list.entry)
            }
            id.startsWith(MIX) -> mixes().find { it.id == id.removePrefix(MIX) }?.let { Page(it.name, it.songs) }
            id.startsWith(SEARCH) -> Page("Search", found(id.removePrefix(SEARCH)).result.song)
            id.startsWith(ALBUM) -> latest(id, library.album(id.removePrefix(ALBUM))).let { Page(it.name, it.song) }
            else -> null
        }
    }

    suspend fun mixes(): List<Mix> {
        val opening = graph.scope.launch { graph.forYou.open() }
        val now = graph.forYou.suggestions
        // The first time they are made from the whole library, which takes longer than the car waits.
        withTimeoutOrNull(8_000) { now.first { it.ready }.also { if (it.mixes.isEmpty()) opening.join() } }
        val seen = now.value
        graph.scope.launch { if (withTimeoutOrNull(120_000) { now.first { it.mixes != seen.mixes } } != null) onChanged(FOR_YOU) }
        return seen.mixes
    }

    private var lastSearch: Pair<String, Found>? = null

    private suspend fun found(query: String): Found {
        lastSearch?.let { if (it.first == query) return it.second }
        return library().searchOnce(query).also { lastSearch = query to it }
    }

    /** What the search in the car shows: songs to play, and the artists, albums and playlists to open. */
    suspend fun search(query: String): List<MediaItem> {
        val text = query.trim()
        if (text.isEmpty()) return emptyList()
        val (found, songsFirst) = found(text)
        val songs = songs(SEARCH + text, Page(null, found.song.take(MOST_FOUND))).filter { it.mediaMetadata.artworkUri != shuffleIcon }
        val others = found.artist.take(3).map { folder("$ARTIST${it.id}", it.name, "Artist", it.coverArt, R.drawable.ic_user_02, grid = true) } +
            named(text).take(3).map { folder("$PLAYLIST${it.id}", it.name, "Playlist", it.coverArt) }
        return (if (songsFirst) songs + others else others + songs) + found.album.take(10).map(::album)
    }

    private fun named(text: String) =
        SearchIndex(graph.library.playlists.value.data.orEmpty()) { listOf(it.name) }.find(text).map { it.item }

    /** "Play … on Loom". Without a name, anything that fits. */
    suspend fun spoken(query: String): Choice? {
        val library = library()
        val text = query.trim()
        fun String.same(other: String) = plain(this) == plain(other)
        if (text.isEmpty()) {
            val mix = mixes().firstOrNull { it.songs.isNotEmpty() }
            return if (mix != null) Choice(mix.songs, 0, mix.name, true) else page(FAVORITES)?.let { Choice(it.songs, 0, it.name, true) }
        }
        val cleaned = text.split(Regex("\\s+")).filterNot { plain(it) in LINKS }.joinToString(" ").ifBlank { text }
        if (FAVOURITE_WORDS.any { text.same(it) || cleaned.same(it) }) return page(FAVORITES)?.let { Choice(it.songs, 0, it.name, true) }
        mixes().find { it.songs.isNotEmpty() && (it.name.same(text) || it.name.same(cleaned) || mixAlias(it.id, text, cleaned)) }
            ?.let { return Choice(it.songs, 0, it.name, true) }
        playlists().find { it.name.same(text) || it.name.same(cleaned) }
            ?.let { return page("$PLAYLIST${it.id}")?.let { list -> Choice(list.songs, 0, list.name, true) } }
        var effective = text
        var found = found(text).result
        // People say "a song by someone" or "música de alguien", in their language.
        if (found.isEmpty && cleaned != text) {
            effective = cleaned
            found = found(cleaned).result
        }
        found.artist.find { it.name.same(text) || it.name.same(effective) }?.let { artist ->
            val songs = library.searchable.value?.catalog?.songs.orEmpty().filter { song -> song.artistId == artist.id || song.everyone().any { it.same(artist.name) } }
            if (songs.isNotEmpty()) return Choice(songs, 0, artist.name, true)
        }
        if (found.song.isNotEmpty()) return Choice(found.song, 0, "Search", false)
        (named(text).ifEmpty { named(effective) }).firstOrNull()?.let { return page("$PLAYLIST${it.id}")?.let { list -> Choice(list.songs, 0, list.name, true) } }
        return found.album.firstOrNull()?.let { page("$ALBUM${it.id}") }?.let { Choice(it.songs, 0, it.name, false) }
    }

    private fun mixAlias(id: String, text: String, cleaned: String): Boolean {
        val aliases = when (id) {
            ForYou.REPEAT -> listOf("on repeat", "en repeticion", "repeticion")
            ForYou.FORGOTTEN -> listOf("forgotten", "olvidadas", "olvidados")
            else -> return false
        }
        return aliases.any { plain(text) == plain(it) || plain(cleaned) == plain(it) }
    }

    private fun plain(text: String) = Normalizer.normalize(text.lowercase(), Normalizer.Form.NFD).filter(Char::isLetterOrDigit)

    suspend fun playlists(): List<Playlist> {
        val lists = graph.library.playlists
        val now = lists.first { it.data != null || !it.loading }
        graph.scope.launch {
            lists.drop(1).first { it.data != now.data }
            onChanged(PLAYLISTS)
        }
        return now.data ?: throw now.error ?: IOException()
    }

    /** The saved answer at once if there is one; the car is told later if the server says something else. */
    private suspend fun <T : Any> latest(id: String, flow: Flow<Loaded<T>>): T {
        val answer = CompletableDeferred<Loaded<T>>()
        graph.scope.launch {
            var last: T? = null
            // A playlist goes on telling of its changes after the server has answered.
            flow.transformWhile { emit(it); it.loading }.filter { it.data != null || !it.loading }.collect {
                answer.complete(it)
                last = it.data
            }
            // Only now is the new answer saved, ready for when the car asks again.
            if (last != answer.await().data) onChanged(id)
        }
        val first = answer.await()
        return first.data ?: throw first.error ?: IOException()
    }

    private fun album(it: Album) = folder("$ALBUM${it.id}", it.name, it.artist, it.coverArt)

    private fun songs(page: String, content: Page): List<MediaItem> {
        if (content.songs.isEmpty()) return emptyList()
        val shuffle = item(SHUFFLE + page, "Shuffle", count(content.songs.size, "song"), shuffleIcon, playable = true)
        return listOf(shuffle) + content.songs.mapIndexed { i, song ->
            item("song|$i|$page|${song.id}", song.title, song.subtitle, song.coverArt?.let(::cover), playable = true, queues = true)
        }
    }

    private fun folder(id: String, title: String, subtitle: String? = null, cover: String? = null, @DrawableRes icon: Int? = null, grid: Boolean = false) =
        item(id, title, subtitle, cover?.let(::cover) ?: icon?.let(::icon), playable = false, grid)

    private fun item(id: String, title: String, subtitle: String?, art: Uri?, playable: Boolean, grid: Boolean = false, queues: Boolean = false): MediaItem {
        val style = Bundle().apply {
            putInt(
                MediaConstants.EXTRAS_KEY_CONTENT_STYLE_BROWSABLE,
                if (grid) MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_GRID_ITEM else MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM,
            )
            putInt(MediaConstants.EXTRAS_KEY_CONTENT_STYLE_PLAYABLE, MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM)
        }
        return MediaItem.Builder().setMediaId(id).setMediaMetadata(
            MediaMetadata.Builder().setTitle(title).setSubtitle(subtitle).setArtist(subtitle.takeIf { playable }).setArtworkUri(art)
                .setIsPlayable(playable).setIsBrowsable(!playable).apply { if (!playable) setExtras(style) }
                .setSupportedCommands(if (queues) listOf(QUEUE.customAction) else emptyList()).build(),
        ).build()
    }

    private fun cover(id: String) = CoverProvider.uri(graph.app, id)

    private fun icon(@DrawableRes id: Int): Uri = Uri.Builder().scheme("android.resource").authority(graph.app.packageName)
        .appendPath("drawable").appendPath(graph.app.resources.getResourceEntryName(id)).build()

    private fun count(n: Int, one: String) = "%,d %s".format(Locale.US, n, if (n == 1) one else one + "s")

    companion object {
        private const val PLAYLISTS = "playlists"
        const val FAVORITES = "favorites"
        val QUEUE = SessionCommand("loom.QUEUE", Bundle.EMPTY)
        private const val FOR_YOU = "foryou"
        const val MIX = "mix/"
        private const val SEARCH = "search/"
        private const val MOST_FOUND = 40
        private val FAVOURITE_WORDS = setOf("favorites", "favourites", "favoritos", "favoritas", "mis favoritos", "mis favoritas", "my favorites", "my favourites")
        private val LINKS = setOf(
            "de", "del", "by", "of", "from", "a", "the", "my", "some", "song", "songs", "music", "track", "tracks",
            "un", "una", "el", "la", "los", "las", "mi", "mis", "cancion", "canciones", "musica", "tema", "temas",
            "playlist", "lista", "album", "disco", "pon", "play",
        )
        const val PLAYLIST = "playlist/"
        private const val ALBUM = "album/"
        private const val ARTIST = "artist/"
        private const val SHUFFLE = "shuffle|"
        private const val PART = "part/"
        /** Media3 cuts a list at 256 kB. */
        private const val MOST_SENT = 250_000
        private const val SONG_WEIGHT = 420
        private const val FOLDER_WEIGHT = 570
    }
}
