package loom.core

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.math.abs

/** Servers send nulls where the spec promises lists or numbers, so everything has a default. */
val LoomJson = Json {
    ignoreUnknownKeys = true
    coerceInputValues = true
    explicitNulls = false
    isLenient = true
}

@Serializable
data class Song(
    val id: String,
    val title: String = "",
    val artist: String? = null,
    val album: String? = null,
    val albumId: String? = null,
    val artistId: String? = null,
    val coverArt: String? = null,
    val duration: Int = 0,
    val track: Int? = null,
    val discNumber: Int? = null,
    val suffix: String? = null,
    /** Of the file on the server. In kilobits a second; the others, only for songs without loss. */
    val bitRate: Int? = null,
    val bitDepth: Int? = null,
    val samplingRate: Int? = null,
    val contentType: String? = null,
    val size: Long? = null,
    val starred: String? = null,
    val replayGain: ReplayGain? = null,
    /** Everyone in the song. Some servers only give the first one as [artist]. */
    val displayArtist: String? = null,
    /** No longer in the library: it can be shown, but not played. */
    val gone: Boolean = false,
    /** Where a radio station is heard. It is live: it has no length, and the server knows nothing about it. */
    val stream: String? = null,
    /** From a podcast. */
    val episode: Boolean = false,
) {
    val live get() = stream != null
    val music get() = !live && !episode
    val albumPage get() = albumId?.takeIf(::inLibrary)
    val artistPage get() = artistId?.takeIf(::inLibrary)
    val number get() = track?.takeIf { it > 0 }
    val disc get() = (discNumber ?: 1).coerceAtLeast(1)
    val subtitle get() = if (live) "Live" else displayArtist?.takeIf { it.isNotBlank() } ?: artist ?: album?.takeIf { episode }.orEmpty()
}

/** One time a song was heard, as it is kept on the server. The short names of [Came] and [Left] are their positions. */
@Serializable
data class PlayRecord(
    val song: String, val title: String = "", val artist: String? = null, val artistId: String? = null,
    val album: String? = null, val albumId: String? = null, val cover: String? = null,
    val started: Long = 0, val listened: Long = 0, val done: Boolean = false, val length: Long = 0,
    val came: Int = 0, val ended: Int = 0, val again: Int = 0,
)

/** [next] is where to go on from. */
@Serializable
data class PlayPage(val ok: Boolean = false, val plays: List<PlayRecord> = emptyList(), val added: Int = 0, val next: Long = 0)

/** How some servers call the music they offer without having it. */
private val ELSEWHERE = listOf("yt:", "ytalb:", "ytart:")

/** Only what the server already has is shown or played, whatever else it offers. */
fun inLibrary(id: String) = ELSEWHERE.none(id::startsWith)

fun List<Song>.inLibrary() = filter { inLibrary(it.id) }

@Serializable
data class ReplayGain(val trackGain: Float? = null, val trackPeak: Float? = null)

/** Servers often only know the year. */
@Serializable
data class ItemDate(val year: Int? = null, val month: Int? = null, val day: Int? = null)

@Serializable
data class Album(
    val id: String,
    val name: String = "",
    val artist: String? = null,
    val artistId: String? = null,
    val coverArt: String? = null,
    val songCount: Int = 0,
    val duration: Int = 0,
    val year: Int? = null,
    val starred: String? = null,
    val releaseTypes: List<String> = emptyList(),
    val played: String? = null,
    val userRating: Int = 0,
    val originalReleaseDate: ItemDate? = null,
    val song: List<Song> = emptyList(),
    /** The ids of the albums of the server that make this one, if they are several: see [joined]. */
    val parts: List<String> = emptyList(),
) {
    val ids get() = parts.ifEmpty { listOf(id) }
    val short get() = releaseTypes.any { it.equals("single", true) || it.equals("ep", true) }

    fun inLibrary() = copy(song = song.inLibrary())
}

@Serializable
data class Artist(
    val id: String,
    val name: String = "",
    val coverArt: String? = null,
    val albumCount: Int = 0,
    val starred: String? = null,
    val album: List<Album> = emptyList(),
) {
    fun inLibrary() = copy(album = album.filter { inLibrary(it.id) })
}

@Serializable
data class Genre(val value: String = "", val albumCount: Int = 0, val songCount: Int = 0)

@Serializable
data class Folder(val id: String, val name: String = "")

@Serializable
data class FolderContents(val folders: List<Folder> = emptyList(), val songs: List<Song> = emptyList()) {
    val isEmpty get() = folders.isEmpty() && songs.isEmpty()
}

/** A podcast. */
@Serializable
data class Show(val id: String, val title: String = "", val description: String? = null, val coverArt: String? = null)

/** Without a [song] until the server has downloaded it. */
@Serializable
data class Episode(
    val id: String, val title: String = "", val published: String? = null, val duration: Int = 0, val song: Song? = null, val show: String? = null,
) {
    /** With the name and the cover of its show, if it is one of [shows]. */
    fun from(shows: List<Show>): Episode {
        val from = shows.find { it.id == show } ?: return this
        return copy(song = song?.copy(album = song.album ?: from.title, coverArt = song.coverArt ?: from.coverArt))
    }
}

@Serializable
data class Playlist(
    val id: String,
    val name: String = "",
    val owner: String? = null,
    val coverArt: String? = null,
    val songCount: Int = 0,
    val duration: Int = 0,
    val changed: String? = null,
    val readonly: Boolean = false,
    val entry: List<Song> = emptyList(),
)

@Serializable
data class SearchResult(
    val artist: List<Artist> = emptyList(),
    val album: List<Album> = emptyList(),
    val song: List<Song> = emptyList(),
) {
    val isEmpty get() = artist.isEmpty() && album.isEmpty() && song.isEmpty()

    fun inLibrary() = SearchResult(artist.filter { inLibrary(it.id) }, album.filter { inLibrary(it.id) }, song.inLibrary())
}

@Serializable
data class ServerQueue(
    val current: String? = null,
    val position: Long = 0,
    val changed: String? = null,
    val changedBy: String? = null,
    val entry: List<Song> = emptyList(),
) {
    val currentIndex get() = entry.indexOfFirst { it.id == current }.coerceAtLeast(0)
    val fromAnotherApp get() = changedBy != null && !changedBy.equals(SubsonicClient.CLIENT, ignoreCase = true)

    /** Who left it, as people call it. */
    val origin
        get() = when (changedBy?.lowercase()) {
            SubsonicClient.CLIENT -> "Loom on Android"
            "loom-ios" -> "Loom on iPhone"
            "loom" -> "Loom on your computer"
            else -> changedBy?.replaceFirstChar(Char::uppercase) ?: "another app"
        }

    /** An app that only opens and closes leaves the queue as it was, under its own name. */
    fun sameAs(queue: PlayQueue, positionMs: Long) =
        queue.current?.song?.id == current && abs(position - positionMs) < 1000 &&
            queue.items.map { it.song }.filter { !it.live }.map { it.id } == entry.map { it.id }

    fun inLibrary() = entry.inLibrary().let { songs -> copy(entry = songs, position = if (songs.any { it.id == current }) position else 0) }
}
