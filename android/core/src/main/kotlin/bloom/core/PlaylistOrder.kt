package bloom.core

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
