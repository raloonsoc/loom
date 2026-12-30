package loom.core

import java.util.UUID

/** Where a page of albums comes from. */
sealed interface AlbumSource {
    /** How to ask the server for it. */
    val params: List<Pair<String, String>>
    /** What to call it in a file, where a genre can have any letter. */
    val key: String get() = "albums-" + UUID.nameUUIDFromBytes("$params".encodeToByteArray())

    data class Sorted(val list: AlbumList) : AlbumSource {
        override val params get() = listOf("type" to list.type)
    }

    data class Genre(val name: String) : AlbumSource {
        override val params get() = listOf("type" to "byGenre", "genre" to name)
    }

    data class Decade(val first: Int) : AlbumSource {
        override val params get() = listOf("type" to "byYear", "fromYear" to "$first", "toYear" to "${first + 9}")
    }
}

data class DecadeCount(val first: Int, val albums: Int)

/** The newest first. */
fun List<Album>.decades(): List<DecadeCount> =
    mapNotNull { album -> album.year?.takeIf { it > 0 } }.groupingBy { it / 10 * 10 }.eachCount().map { DecadeCount(it.key, it.value) }.sortedByDescending { it.first }

/** What Library offers, in the order of the desktop's sidebar. */
enum class LibrarySection {
    Albums, Artists, Genres, Years, Favorites, Folders, Radio, Podcasts, Downloads;

    companion object {
        /** What not every server has. */
        val optional = setOf(Folders, Radio, Podcasts)

        fun offered(found: Set<LibrarySection>): List<LibrarySection> = entries.filter { it !in optional || it in found }
    }
}
