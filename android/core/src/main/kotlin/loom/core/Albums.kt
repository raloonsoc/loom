package loom.core

import java.time.Instant

private val BETWEEN = Regex("\\s*[,;/]\\s*|\\s+(?:&|x|feat\\.?|ft\\.?)\\s+", RegexOption.IGNORE_CASE)

private fun names(artist: String?) = artist.orEmpty().trim().split(BETWEEN).map { it.lowercase() }

/** What all of them start with, in whole names: "Mora & Yandel" and "Mora & SAIKO" are by "Mora". */
private fun commonArtist(artists: List<String>): String {
    val shortest = artists.minBy { names(it).size }.trim()
    val lists = artists.map(::names)
    val shared = lists.minOf { it.size }.let { most -> (0 until most).takeWhile { i -> lists.all { it[i] == lists[0][i] } }.size }
    if (shared == names(shortest).size) return shortest
    return shortest.substring(0, BETWEEN.findAll(shortest).elementAt(shared - 1).range.first)
}

/**
 * Some servers make a different album for each group of artists that sing in it. Those become one, with all their ids in
 * [Album.parts]. Two albums by exactly the same artist are left alone: the server had another reason to tell them apart.
 */
fun List<Album>.joined(): List<Album> {
    val groups = LinkedHashMap<Any, MutableList<MutableList<Album>>>()
    val order = ArrayList<MutableList<Album>>()
    for (album in this) {
        val first = names(album.artist).first()
        val alone = album.name.isBlank() || first.isEmpty()
        val alike = groups.getOrPut(if (alone) album.id else Triple(album.name.trim().lowercase(), first, album.short)) { ArrayList() }
        val group = alike.find { group ->
            group.none { names(it.artist) == names(album.artist) } &&
                (known(album.year) == null || group.all { known(it.year) == null || it.year == album.year })
        }
        if (group != null) group += album else mutableListOf(album).also { alike += it; order += it }
    }
    return order.map { if (it.size == 1) it[0] else join(it) }
}

private fun known(year: Int?) = year?.takeIf { it > 0 }

private fun join(albums: List<Album>): Album {
    // The same one whatever the order, so that it is always opened by the same id.
    val main = albums.minWith(compareBy<Album> { names(it.artist).size }.thenByDescending { it.songCount }.thenBy { it.id })
    return main.copy(
        artist = commonArtist(albums.map { it.artist.orEmpty() }),
        coverArt = main.coverArt ?: albums.firstNotNullOfOrNull { it.coverArt },
        songCount = albums.sumOf { it.songCount }, duration = albums.sumOf { it.duration },
        year = known(main.year) ?: albums.firstNotNullOfOrNull { known(it.year) },
        starred = albums.firstNotNullOfOrNull { it.starred },
        played = albums.maxBy { it.playedAt ?: Instant.MIN }.played, userRating = albums.maxOf { it.userRating },
        originalReleaseDate = main.originalReleaseDate ?: albums.firstNotNullOfOrNull { it.originalReleaseDate },
        parts = main.ids + (albums - main).flatMap { it.ids }.sorted(),
    )
}

/** The whole album from the pages of its [parts][Album.parts]. */
fun wholeAlbum(pages: List<Album>): Album {
    if (pages.size == 1) return pages[0]
    val songs = pages.flatMap { it.song }.distinctBy { it.id }
    return join(pages).copy(song = songs.sortedWith(compareBy({ it.disc }, { it.number ?: Int.MAX_VALUE })))
}
