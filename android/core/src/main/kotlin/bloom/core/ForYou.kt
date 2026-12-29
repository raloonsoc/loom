package bloom.core

import kotlin.math.ln
import kotlin.math.pow
import kotlin.random.Random
import kotlinx.serialization.Serializable

/** Why a song started. */
enum class Came { Next, Chosen, Back }

/** Why it stopped. [Unknown] is for what was heard before this was written down. */
enum class Left { Unknown, Finished, Skipped, Changed }

/** One time a song was heard. */
data class Heard(
    val song: String, val title: String, val artist: String?, val startedAt: Long,
    val listenedMs: Long, val lengthMs: Long, val came: Came = Came.Next, val left: Left = Left.Unknown,
    /** Started again from the beginning without leaving it. */
    val again: Int = 0,
)

@Serializable
data class Mix(
    val id: String,
    val name: String,
    val note: String = "",
    /** The picture of its main artist, or of one of its songs. */
    val cover: String? = null,
    val songs: List<Song> = emptyList(),
)

/** Everyone in a song, one by one. */
fun Song.everyone(): List<String> = subtitle.split(BETWEEN).map { it.trim() }.filter { it.isNotEmpty() }

private val BETWEEN = Regex("""[,;/•]|\s[&+]\s|\s(?:feat|ft)\.?\s""", RegexOption.IGNORE_CASE)
private fun key(name: String) = words(name).joinToString(" ")

/** The same song under another id, such as one from outside the library. */
fun Song.sameKey() = key(title.replace(NOTES, "")) + "|" + key(everyone().firstOrNull().orEmpty())

private val NOTES = Regex("""\s*[(\[](?:feat|ft|con|with)\b[^)\]]*[)\]]""", RegexOption.IGNORE_CASE)

/** What someone likes, worked out from what they listen to. Everything happens on the phone. */
class Taste(
    history: List<Heard>,
    private val songs: List<Song>,
    starred: Set<String>,
    private val hidden: Set<String>,
    private val now: Long,
) {
    private val known = songs.associateBy { it.id }
    private val history = history.sortedBy { it.startedAt }
    private val starredSongs = songs.filter { it.id in starred || it.starred != null }
    private val lastHeard = HashMap<String, Long>()
    private val liking = HashMap<String, Double>()
    private val artists = HashMap<String, Double>()
    private val names = HashMap<String, String>()
    private val everyone = HashMap<String, List<String>>()

    init {
        this.history.forEach { heard ->
            if (heard.listenedMs >= 5000) lastHeard[heard.song] = heard.startedAt
            val value = value(heard) * fade(heard.startedAt, 45.0)
            liking.merge(heard.song, value, Double::plus)
            // Songs from outside the library also say which artists are liked.
            val people = known[heard.song]?.let(::artistsOf) ?: Song(heard.song, artist = heard.artist).everyone().map(::named)
            people.forEach { artists.merge(it, value / people.size.coerceAtLeast(1).toDouble().pow(0.5), Double::plus) }
        }
        starredSongs.forEach { song ->
            liking.merge(song.id, 2.0, Double::plus)
            artistsOf(song).forEach { artists.merge(it, 1.0, Double::plus) }
        }
        // Someone who keeps many songs of an artist likes them, even before anything is heard here.
        songs.flatMap { artistsOf(it) }.groupingBy { it }.eachCount().forEach { (who, count) -> artists.merge(who, ln(1.0 + count) * 0.6, Double::plus) }
        songs.filter { it.id in hidden }.flatMap { artistsOf(it) }.groupingBy { it }.eachCount()
            .forEach { (who, count) -> if (count >= 3) artists.computeIfPresent(who) { _, liked -> liked * 0.5.pow(count - 2) } }
    }

    private fun named(name: String) = key(name).also { names.putIfAbsent(it, name) }
    private fun artistsOf(song: Song) = everyone.getOrPut(song.id) { song.everyone().map(::named).distinct() }
    private fun fade(at: Long, halfDays: Double) = 0.5.pow((now - at).coerceAtLeast(0) / DAY / halfDays)

    private fun part(heard: Heard): Double {
        val length = heard.lengthMs.takeIf { it > 0 } ?: ((known[heard.song]?.duration ?: 0) * 1000L)
        return if (length <= 0) 0.5 else (heard.listenedMs.toDouble() / length).coerceIn(0.0, 1.0)
    }

    /** From about -1, taken off at once, to more than 2, asked for and heard again. */
    internal fun value(heard: Heard): Double {
        val part = part(heard)
        val base = when {
            part >= 0.85 || heard.left == Left.Finished -> 1.0
            part >= 0.5 -> 0.5
            heard.left == Left.Skipped -> -(1 - part)
            heard.left == Left.Unknown -> -0.2
            else -> 0.0
        }
        val wanted = when (heard.came) {
            Came.Next -> 0.0
            Came.Chosen -> 0.6
            Came.Back -> 1.0
        }
        return base + (if (base > 0) wanted else 0.0) + heard.again.coerceAtMost(3) * 0.8
    }

    fun likes(song: Song): Double = liking[song.id] ?: 0.0
    fun likesArtist(name: String): Double = artists[key(name)] ?: 0.0

    private fun offered(song: Song) = song.id !in hidden && likes(song) > DISLIKED

    /** How likely a song is to be picked: liked ones more, just heard ones less, and always some chance for the rest. */
    private fun weight(song: Song): Double {
        val liked = likes(song).coerceIn(-1.5, 6.0)
        val artist = artistsOf(song).maxOfOrNull { artists[it] ?: 0.0 } ?: 0.0
        val rest = lastHeard[song.id]?.let { 1 - 0.7 * 0.5.pow((now - it) / DAY / 1.5) } ?: 1.0
        return (0.6 + liked * 0.5).coerceAtLeast(0.05) * (1 + artist.coerceIn(0.0, 30.0) / 10) * rest
    }

    private fun <T> List<T>.drawn(random: Random, weight: (T) -> Double): List<T> =
        map { it to random.nextDouble().coerceAtLeast(1e-9).pow(1 / weight(it).coerceAtLeast(1e-6)) }.sortedByDescending { it.second }.map { it.first }

    /** Which artists go together: they share songs, or are listened to one after the other. */
    private fun ties(): Map<String, Map<String, Double>> {
        val ties = HashMap<String, HashMap<String, Double>>()
        fun tie(a: String, b: String, by: Double) {
            if (a == b) return
            ties.getOrPut(a, ::HashMap).merge(b, by, Double::plus)
            ties.getOrPut(b, ::HashMap).merge(a, by, Double::plus)
        }
        songs.forEach { song ->
            val people = artistsOf(song)
            for (i in people.indices) for (j in i + 1 until people.size) tie(people[i], people[j], 1.0)
        }
        val liked = history.filter { value(it) > 0 && it.song in known }
        liked.zipWithNext().forEach { (a, b) ->
            if (b.startedAt - a.startedAt > 30 * 60_000) return@forEach
            val from = artistsOf(known.getValue(a.song)).firstOrNull() ?: return@forEach
            val to = artistsOf(known.getValue(b.song)).firstOrNull() ?: return@forEach
            tie(from, to, 0.4 * fade(b.startedAt, 45.0))
        }
        return ties
    }

    /** A few lists of what is liked, each around artists that go together. The same [seed] gives the same ones. */
    fun mixes(seed: Long, pictures: Map<String, String>, count: Int = 4, size: Int = 50): List<Mix> {
        val random = Random(seed)
        val ties = ties()
        val by = HashMap<String, MutableList<Song>>()
        songs.filter(::offered).forEach { song -> artistsOf(song).forEach { by.getOrPut(it, ::mutableListOf).add(song) } }
        val used = HashSet<String>()
        val led = HashSet<String>()
        val found = mutableListOf<Mix>()
        val ranked = by.keys.sortedWith(compareByDescending<String> { artists[it] ?: 0.0 }.thenBy { it })
        repeat(count) {
            val leaders = ranked.filter { it !in led && by.getValue(it).count { song -> song.id !in used } >= 3 }.take(LEADERS)
            val leader = leaders.drawn(random) { (artists[it] ?: 0.0).coerceAtLeast(0.1).pow(2) }.firstOrNull() ?: return@repeat
            val group = linkedSetOf(leader)
            fun room() = group.flatMap { by.getValue(it) }.distinctBy { it.id }.count { it.id !in used }
            var close = 1
            while (group.size < MOST_ARTISTS && (group.size < FEWEST_ARTISTS || room() < size * 1.6)) {
                val near = HashMap<String, Double>()
                group.forEachIndexed { i, one -> ties[one]?.forEach { (other, by) -> near.merge(other, by / (i + 1), Double::plus) } }
                val next = near.keys.filter { it !in group && it !in led && it in by }
                    .drawn(random) { near.getValue(it) * (1 + (artists[it] ?: 0.0).coerceAtLeast(0.0)) }.firstOrNull()
                if (next != null) close++
                // Without anyone close, whoever is liked most, but only if songs are missing.
                group += next ?: (if (room() < size) ranked.firstOrNull { it !in group && it !in led } else null) ?: break
            }
            val limit = maxOf(size / group.size * 2, 8)
            val taken = HashMap<String, Int>()
            val songs = group.flatMap { by.getValue(it) }.distinctBy { it.id }.filter { it.id !in used }.drawn(random, ::weight).filter { song ->
                val main = artistsOf(song).first { it in group }
                taken.merge(main, 1, Int::plus)!! <= limit
            }.take(size)
            if (songs.size < FEWEST_SONGS) return@repeat
            used += songs.map { it.id }
            led += group.take(close.coerceAtMost(3))
            val present = songs.flatMap(::artistsOf).groupingBy { it }.eachCount()
            val people = listOf(leader) + group.drop(1).sortedByDescending { present[it] ?: 0 }
            val order = Shuffle.balanced(songs, emptyMap(), now, random).map(songs::get)
            val number = found.size + 1
            found += Mix(
                "mix$number", "Mix $number", people.filter { (present[it] ?: 0) > 0 }.take(3).joinToString(", ") { names[it] ?: it },
                people.firstNotNullOfOrNull { pictures[it] } ?: order.firstNotNullOfOrNull { it.coverArt }, order,
            )
        }
        return found
    }

    /** What is playing the most lately. */
    fun onRepeat(size: Int = 30): List<Song> {
        val score = HashMap<String, Double>()
        val times = HashMap<String, Int>()
        history.filter { now - it.startedAt < 30 * DAY }.forEach {
            val value = value(it)
            score.merge(it.song, value * fade(it.startedAt, 8.0), Double::plus)
            if (value > 0) times.merge(it.song, 1 + it.again, Int::plus)
        }
        return score.filter { (id, s) -> s > 0 && (times[id] ?: 0) >= 2 }.toList().sortedByDescending { it.second }
            .mapNotNull { known[it.first] }.filter { it.id !in hidden }.take(size)
    }

    /** Liked once, and not heard for a long time. */
    fun forgotten(seed: Long, starredAt: (Song) -> Long?, size: Int = 50): List<Song> {
        val before = now - 45 * DAY
        val once = HashMap<String, Double>()
        history.forEach { once.merge(it.song, value(it), Double::plus) }
        starredSongs.forEach { song -> if ((starredAt(song) ?: now) < before) once.merge(song.id, 2.0, Double::plus) }
        return once.filter { (id, liked) -> liked >= 2 && (lastHeard[id] ?: 0) < before }.keys.sorted()
            .mapNotNull { known[it] }.filter { it.id !in hidden }.drawn(Random(seed)) { once.getValue(it.id) }.take(size)
    }

    companion object {
        private const val DAY = 86_400_000.0
        private const val DISLIKED = -1.2
        private const val LEADERS = 12
        private const val FEWEST_ARTISTS = 3
        private const val MOST_ARTISTS = 8
        private const val FEWEST_SONGS = 10

        /** Pictures of artists, to be found by any of the ways their name is written. */
        fun pictures(artists: List<Artist>) = artists.mapNotNull { artist -> artist.coverArt?.let { key(artist.name) to it } }.toMap()
    }
}
