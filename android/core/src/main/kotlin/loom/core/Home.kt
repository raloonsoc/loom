package loom.core

import java.io.IOException
import java.time.Duration
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.time.temporal.ChronoUnit
import java.util.Locale
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.serialization.Serializable

/** The lists of albums a server makes, by the name it knows them by. */
enum class AlbumList(val type: String) {
    Recent("recent"), Added("newest"), MostPlayed("frequent"), Rated("highest"), Random("random"), Starred("starred"), Name("alphabeticalByName"),
}

/** [next] is where the following page starts, if there is one. */
data class AlbumPage(val albums: List<Album>, val next: Int?)

private val HOME = AlbumList.entries - AlbumList.Name

/** What the server last said for the first page. [day] is when the random albums were drawn: they last until the next one. */
@Serializable
data class HomeLists(val day: Long = -1, val lists: Map<AlbumList, List<Album>> = emptyMap()) {
    /** Asks for every list at once. One without an answer stays as it was, and its error comes too. */
    suspend fun refreshed(today: Long, all: Boolean = false, ask: suspend (AlbumList) -> List<Album>): Pair<HomeLists, IOException?> = coroutineScope {
        val answers = HOME.filter { all || it != AlbumList.Random || day != today }.map { list ->
            async {
                try {
                    Triple(list, ask(list), null)
                } catch (error: IOException) {
                    Triple(list, null, error)
                }
            }
        }.awaitAll()
        val new = answers.mapNotNull { (list, albums) -> albums?.let { list to it } }.toMap()
        HomeLists(if (AlbumList.Random in new) today else day, lists + new) to answers.firstNotNullOfOrNull { it.third }
    }
}

enum class Shelf { Added, MostPlayed, Rediscover, Random }

data class Anniversary(val album: Album, val years: Int)

/** The first page of the app, with the same sections as the desktop's. Those without music are empty or missing. */
data class Home(
    val featured: Album? = null,
    val recent: List<Album> = emptyList(),
    val onThisDay: List<Anniversary> = emptyList(),
    val shelves: Map<Shelf, List<Album>> = emptyMap(),
) {
    val isEmpty get() = this == Home()

    companion object {
        private const val RECENT = 7
        private val FORGOTTEN = Duration.ofDays(30)

        fun of(lists: HomeLists, library: List<Album>, account: String, now: ZonedDateTime): Home {
            fun list(which: AlbumList) = lists.lists[which].orEmpty()
            val lately = list(AlbumList.Recent).mapTo(HashSet()) { it.id }
            val forgotten = (list(AlbumList.Starred) + list(AlbumList.Rated).filter { it.userRating > 0 })
                .filter { album -> album.playedAt?.let { Duration.between(it, now.toInstant()) >= FORGOTTEN } ?: (album.id !in lately) }
            val featured = ofTheDay(forgotten.ifEmpty { list(AlbumList.Random) }, account, now.toLocalDate())
            return Home(
                featured,
                list(AlbumList.Recent).sortedByDescending { it.playedAt ?: Instant.MIN }.take(RECENT),
                library.mapNotNull { album -> album.originalReleaseDate?.yearsAgo(now.toLocalDate())?.let { Anniversary(album, it) } }.sortedBy { it.years },
                Shelf.entries.associateWith { shelf ->
                    when (shelf) {
                        Shelf.Added -> list(AlbumList.Added)
                        Shelf.MostPlayed -> list(AlbumList.MostPlayed)
                        Shelf.Rediscover -> forgotten.distinctBy { it.id }.filter { it.id != featured?.id }.sortedBy { it.id }
                        Shelf.Random -> list(AlbumList.Random)
                    }
                }.filterValues { it.isNotEmpty() },
            )
        }

        /** The same one all day, and another tomorrow. */
        private fun ofTheDay(albums: List<Album>, account: String, today: LocalDate): Album? {
            val sorted = albums.distinctBy { it.id }.sortedBy { it.id }
            return if (sorted.isEmpty()) null else sorted[Math.floorMod(account.hashCode() + today.toEpochDay(), sorted.size)]
        }
    }
}

val Album.playedAt: Instant? get() = instant(played)

/** A time as servers write it. */
fun instant(text: String?): Instant? = try {
    text?.let { OffsetDateTime.parse(it).toInstant() }
} catch (_: DateTimeParseException) {
    null
}

fun ItemDate.yearsAgo(today: LocalDate): Int? =
    if (year != null && year < today.year && month == today.monthValue && day == today.dayOfMonth) today.year - year else null

fun greeting(hour: Int): String = when (hour) {
    in 5..11 -> "Good morning"
    in 12..17 -> "Good afternoon"
    else -> "Good evening"
}

private val WEEKDAY = DateTimeFormatter.ofPattern("EEE", Locale.ENGLISH)
private val THIS_YEAR = DateTimeFormatter.ofPattern("MMM d", Locale.ENGLISH)
private val ANOTHER_YEAR = DateTimeFormatter.ofPattern("MMM d yyyy", Locale.ENGLISH)

fun ago(played: Instant, now: ZonedDateTime): String {
    val then = played.atZone(now.zone)
    val minutes = Duration.between(then, now).toMinutes()
    return when (ChronoUnit.DAYS.between(then.toLocalDate(), now.toLocalDate())) {
        in Long.MIN_VALUE..0 -> if (minutes < 1) "NOW" else if (minutes < 60) "${minutes}M AGO" else "${minutes / 60}H AGO"
        1L -> "YESTERDAY"
        in 2..6 -> WEEKDAY.format(then).uppercase(Locale.ENGLISH)
        else -> (if (then.year == now.year) THIS_YEAR else ANOTHER_YEAR).format(then).uppercase(Locale.ENGLISH)
    }
}
