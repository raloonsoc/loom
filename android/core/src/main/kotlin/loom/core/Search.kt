package loom.core

import java.text.Normalizer
import kotlinx.serialization.Serializable

/** Every song, album and artist of the server, kept on the phone to search them. */
@Serializable
data class Catalog(
    val songs: List<Song> = emptyList(),
    val albums: List<Album> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val readAt: Long = 0,
)

private val MARKS = Regex("\\p{M}+")
private val APOSTROPHES = Regex("['’‘`´′]")
private val INITIALS = Regex("(?<![\\p{L}\\p{N}])(?:\\p{L}\\.){2,}(?:\\p{L}(?![\\p{L}\\p{N}]))?")
private val BREAKS = Regex("[^\\p{L}\\p{N}]+")
private val RELEASE = Regex("\\s+-\\s+(single|ep)$", RegexOption.IGNORE_CASE)

/** Words people write between names, or leave out. They only count if they are found. */
private val JOINERS = setOf("y", "e", "and", "x", "con", "with", "ft", "feat", "featuring", "de", "del", "by", "por", "the")

/** The words of a text without accents, capitals or punctuation: "A$AP Rocky" is "asap rocky". */
internal fun words(text: String): List<String> {
    val plain = Normalizer.normalize(text, Normalizer.Form.NFKD).replace(MARKS, "").lowercase()
        .replace('$', 's').replace("ß", "ss").replace("ø", "o").replace("ł", "l").replace("æ", "ae")
        .replace(APOSTROPHES, "").replace(INITIALS) { it.value.replace(".", "") }
    return plain.split(BREAKS).filter { it.isNotEmpty() }
}

/** [weight] is out of 10. */
private class Field(text: String?, val weight: Int) {
    val words = text?.let(::words).orEmpty()
    val joined = words.joinToString("")
}

/** Finds things by any words of their name, artist and album, in any order. The best come first. */
class SearchIndex<T>(items: List<T>, fields: (T) -> List<String?>) {
    private class Entry<T>(val item: T, val fields: List<Field>)

    private val entries = items.map { item -> Entry(item, fields(item).mapIndexed { i, text -> Field(text, WEIGHTS[i]) }) }

    data class Hit<T>(val item: T, val index: Int, val score: Int)

    fun find(query: String, limit: Int = Int.MAX_VALUE): List<Hit<T>> {
        val asked = words(query)
        if (asked.isEmpty()) return emptyList()
        // Spelling mistakes are only forgiven when there is nothing written just like that.
        return find(asked, false, limit).ifEmpty { find(asked, true, limit) }
    }

    private fun find(asked: List<String>, typos: Boolean, limit: Int): List<Hit<T>> {
        val hits = ArrayList<Hit<T>>()
        entries.forEachIndexed { i, entry ->
            val score = score(entry.fields, asked, typos)
            if (score > 0) hits += Hit(entry.item, i, score)
        }
        hits.sortByDescending { it.score }
        return if (hits.size > limit) hits.subList(0, limit).toList() else hits
    }

    private fun score(fields: List<Field>, asked: List<String>, typos: Boolean): Int {
        val whole = asked.joinToString("")
        var total = 0
        var counted = 0
        for ((n, word) in asked.withIndex()) {
            val best = fields.maxOf { quality(word, it, typos, last = n == asked.lastIndex) * it.weight }
            // "blackpink" is also "black pink", and "mi gente" also "migente".
            if (best > 0) counted++ else if (word !in JOINERS || asked.size == 1) return together(fields, whole)
            total += best
        }
        if (counted == 0) return together(fields, whole)
        val name = fields.first()
        var score = total / counted
        if (name.words.isNotEmpty()) {
            if (name.joined == whole) score += 1000
            else if (name.words.all { it in asked }) score += 500
            else if (name.joined.startsWith(whole)) score += 200
        }
        return score
    }

    private fun together(fields: List<Field>, whole: String): Int {
        if (whole.length < 4) return 0
        return fields.maxOf { if (it.joined == whole) 90 * it.weight else if (whole in it.joined) 20 * it.weight else 0 }
    }

    private fun quality(word: String, field: Field, typos: Boolean, last: Boolean): Int {
        var best = if (field.joined == word) 100 else 0
        for (there in field.words) {
            val now = when {
                there == word -> 100
                // The last word is probably still being written.
                there.startsWith(word) -> if (last) 70 else 50
                word.length >= 3 && word in there -> 15
                typos && alike(word, there) -> 10
                else -> 0
            }
            if (now > best) best = now
        }
        return best
    }

    private companion object {
        val WEIGHTS = listOf(10, 9, 4, 9)
    }
}

/** Whether [asked] is [there], or how it starts, with a slip: one from four letters, two from eight. */
internal fun alike(asked: String, there: String): Boolean {
    val slips = if (asked.length >= 8) 2 else if (asked.length >= 4) 1 else return false
    if (there.length < asked.length - slips) return false
    var before = IntArray(0)
    var previous = IntArray(there.length + 1) { it }
    for (i in 1..asked.length) {
        val row = IntArray(there.length + 1)
        row[0] = i
        for (j in 1..there.length) {
            val same = asked[i - 1] == there[j - 1]
            row[j] = minOf(row[j - 1] + 1, previous[j] + 1, previous[j - 1] + if (same) 0 else 1)
            if (i > 1 && j > 1 && asked[i - 1] == there[j - 2] && asked[i - 2] == there[j - 1]) row[j] = minOf(row[j], before[j - 2] + 1)
        }
        before = previous
        previous = row
    }
    return previous.any { it <= slips }
}

fun songIndex(songs: List<Song>) = SearchIndex(songs) { listOf(it.title, it.artist, it.album, it.displayArtist) }

private fun albumIndex(albums: List<Album>) = SearchIndex(albums) { listOf(it.name.replace(RELEASE, ""), it.artist) }

private fun artistIndex(artists: List<Artist>) = SearchIndex(artists) { listOf(it.name) }

/** How many of each kind a search shows. */
private const val MOST = 60

/** What the phone knows, first, and then whatever else the server adds. */
class CatalogIndex(val catalog: Catalog = Catalog()) {
    private val known = (catalog.songs.map { it.id } + catalog.albums.map { it.id } + catalog.artists.map { it.id }).toHashSet()
    private val songs = songIndex(catalog.songs)
    /** The albums as they are shown, by the id of each of their parts. */
    private val whole = HashMap<String, Album>()
    /** One per album, also those the server has split. */
    val albums: List<Album> = catalog.albums.joined().onEach { album -> album.ids.forEach { whole[it] = album } }
    /** For each album the server has split, the ids of all its parts. */
    val parts: Map<String, List<String>> = whole.filterValues { it.parts.isNotEmpty() }.mapValues { it.value.parts }
    // Each part is searched by its own artists.
    private val albumWords = albumIndex(catalog.albums)
    private val artists = artistIndex(catalog.artists)

    fun find(query: String): Found {
        val songs = songs.find(query, MOST)
        val albums = albumWords.find(query)
        val artists = artists.find(query, MOST)
        val others = maxOf(albums.firstOrNull()?.score ?: 0, artists.firstOrNull()?.score ?: 0)
        return Found(
            SearchResult(artists.map { it.item }, albums.mapNotNull { whole[it.item.id] }.distinctBy { it.id }.take(MOST), songs.map { it.item }),
            songsFirst = (songs.firstOrNull()?.score ?: 0) > others,
        )
    }

    /** Adds what the server found, except what is known here and was not a match: servers also look inside words. */
    fun add(found: Found, more: SearchResult): Found = if (found.result.isEmpty) found.plus(more) else found.plus(
        SearchResult(more.artist.filter { it.id !in known }, more.album.filter { it.id !in known }, more.song.filter { it.id !in known }),
    )
}

/** The one thing of a search that fits best. */
sealed interface Top {
    data class OfArtist(val artist: Artist) : Top
    data class OfAlbum(val album: Album) : Top
    data class OfSong(val song: Song) : Top
}

/** Null when nothing here is called like that: a server may also find things by what is not shown. */
fun SearchResult.top(query: String): Top? = listOfNotNull(
    artistIndex(artist).find(query, 1).firstOrNull()?.let { it.score to Top.OfArtist(it.item) },
    albumIndex(album).find(query, 1).firstOrNull()?.let { it.score to Top.OfAlbum(it.item) },
    songIndex(song).find(query, 1).firstOrNull()?.let { it.score to Top.OfSong(it.item) },
).maxByOrNull { it.first }?.second

data class Found(val result: SearchResult = SearchResult(), val songsFirst: Boolean = false) {
    fun plus(more: SearchResult): Found {
        val songIds = result.song.mapTo(HashSet()) { it.id }
        val albumIds = result.album.flatMapTo(HashSet()) { it.ids }
        val artistIds = result.artist.mapTo(HashSet()) { it.id }
        return copy(
            SearchResult(
                result.artist + more.artist.filter { artistIds.add(it.id) },
                (result.album + more.album.filter { albumIds.add(it.id) }).joined(),
                result.song + more.song.filter { songIds.add(it.id) },
            ),
            songsFirst = songsFirst || (result.isEmpty && more.song.isNotEmpty() && more.artist.isEmpty() && more.album.isEmpty()),
        )
    }
}
