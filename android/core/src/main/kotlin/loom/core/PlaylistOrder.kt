package loom.core

import java.text.Collator
import kotlinx.serialization.Serializable

enum class PlaylistSort { Name, Recent, Custom }

/** How the playlists are listed. Subsonic has no such thing, so each phone keeps its own. */
@Serializable
data class PlaylistOrder(val sort: PlaylistSort = PlaylistSort.Name, val custom: List<String> = emptyList()) {
    fun arrange(lists: List<Playlist>): List<Playlist> = when (sort) {
        PlaylistSort.Name -> lists.sortedWith(compareBy(Collator.getInstance()) { it.name })
        // Dates come as ISO 8601 in UTC, which sorts as text.
        PlaylistSort.Recent -> lists.sortedByDescending { it.changed.orEmpty() }
        // Playlists made after arranging them have no place yet and go first, where they are seen.
        PlaylistSort.Custom -> {
            val place = custom.withIndex().associate { it.value to it.index }
            lists.sortedBy { place[it.id] ?: -1 }
        }
    }
}

/** With what is at [from] moved to [to]. The same if there is nothing there. */
fun <T> List<T>.moved(from: Int, to: Int): List<T> =
    if (from !in indices || to !in indices) this else toMutableList().apply { add(to, removeAt(from)) }

/** Its cover or, if the server has none for it, those of the first four albums in it. With fewer than four, the first one. */
fun Playlist.pictures(songs: List<Song>): List<String> {
    if (coverArt != null) return listOf(coverArt)
    val found = songs.asSequence().filter { it.coverArt != null }.distinctBy { it.albumId ?: it.id }.mapNotNull { it.coverArt }.take(4).toList()
    return if (found.size == 4) found else found.take(1)
}
