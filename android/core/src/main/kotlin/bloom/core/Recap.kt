package bloom.core

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

/** The year in music, from January to the end of November. What there was too little of is null and is not shown. */
data class Recap(
    val year: Int,
    val minutes: Long,
    /** Minutes of each day since 1 January. */
    val days: List<Float>,
    val biggest: LocalDate,
    val artist: TopArtist,
    val artists: List<String>,
    val songs: List<Counted>,
    val streak: Streak?,
    /** Minutes at each hour of the day. */
    val hours: List<Float>,
    val craze: Craze?,
    /** What was played most each month, from January to November. */
    val months: List<Song?>,
    /** The songs of the year that are in the library. */
    val playlist: List<Song>,
) {
    /** A song that is no longer in the library is marked as gone. */
    data class Counted(val song: Song, val plays: Int)
    data class TopArtist(val name: String, val picture: String?, val plays: Int, val songs: Int, val days: Int, val best: Song)
    data class Streak(val from: LocalDate, val to: LocalDate) {
        val days get() = (to.toEpochDay() - from.toEpochDay()).toInt() + 1
    }
    data class Craze(val song: Song, val on: LocalDate, val times: Int)

    companion object {
        /** The year whose summary can be seen on [day]: only in the first two weeks of December. */
        fun yearOn(day: LocalDate): Int? = day.year.takeIf { day.monthValue == 12 && day.dayOfMonth <= 14 }

        fun first(year: Int): LocalDate = LocalDate.of(year, 1, 1)
        fun last(year: Int): LocalDate = LocalDate.of(year, 11, 30)

        /**
         * Null when there is too little to tell. Songs go by title and artist, as their ids change over a year,
         * and [catalog] says what they are called now.
         */
        fun of(year: Int, plays: List<PlayRecord>, catalog: Catalog, zone: ZoneId): Recap? {
            val start = first(year)
            val from = start.atStartOfDay(zone).toInstant().toEpochMilli()
            val until = last(year).plusDays(1).atStartOfDay(zone).toInstant().toEpochMilli()
            val names = catalog.artists.associateBy { words(it.name).joinToString(" ") }
            val pictures = Taste.pictures(catalog.artists)
            val byId = catalog.songs.associateBy { it.id }
            val byKey = HashMap<String, Song>(catalog.songs.size * 2)
            catalog.songs.forEach { byKey.putIfAbsent(it.sameKey(), it) }

            class One(val play: PlayRecord, val song: String, val day: LocalDate, val hour: Int)

            val keys = HashMap<Pair<String, String?>, String>()
            val all = plays.filter { it.started in from until until && it.title.isNotBlank() }.sortedBy { it.started }.map { play ->
                val at = Instant.ofEpochMilli(play.started).atZone(zone)
                val key = keys.getOrPut(play.title to play.artist) { Song(play.song, play.title, play.artist).sameKey() }
                One(play, key, at.toLocalDate(), at.hour)
            }
            val done = all.filter { it.play.done }
            val bySong = done.groupBy { it.song }
            if (done.size < FEWEST_PLAYS || bySong.size < TOP) return null

            fun songOf(some: List<One>): Song {
                val play = some.last().play
                return byId[play.song]?.takeIf { it.sameKey() == some.last().song } ?: byKey[some.last().song] ?: Song(
                    play.song, play.title, play.artist, play.album, play.albumId, play.artistId, some.lastOrNull { it.play.cover != null }?.play?.cover,
                    (play.length / 1000).toInt(), gone = true,
                )
            }
            fun List<One>.time() = sumOf { it.play.listened }
            fun ranked(some: Map<String, List<One>>) = some.values.sortedWith(compareByDescending<List<One>> { it.size }.thenByDescending { it.time() })

            val ranking = ranked(bySong)
            val songs = ranking.take(TOP).map { Counted(songOf(it), it.size) }

            // The first one of a song with several, unless together they are someone's name.
            val called = HashMap<String?, String>()
            fun artistOf(one: One) = called.getOrPut(one.play.artist) {
                val whole = one.play.artist.orEmpty()
                if (words(whole).joinToString(" ") in names) whole else Song("", artist = whole).everyone().firstOrNull().orEmpty()
            }
            fun plain(name: String) = words(name).joinToString(" ").ifEmpty { name }
            val byArtist = done.filter { artistOf(it).isNotEmpty() }.groupBy { plain(artistOf(it)) }
            val stars = ranked(byArtist)
            val star = stars.firstOrNull() ?: return null
            fun nameOf(some: List<One>) = artistOf(some.last()).let { names[plain(it)]?.name ?: it }
            val theirs = ranked(star.groupBy { it.song }).map(::songOf)

            val perDay = LongArray((last(year).toEpochDay() - start.toEpochDay()).toInt() + 1)
            val perHour = LongArray(24)
            all.forEach {
                perDay[(it.day.toEpochDay() - start.toEpochDay()).toInt()] += it.play.listened
                perHour[it.hour] += it.play.listened
            }

            var run = 0
            var longest = 0
            var ends = 0
            perDay.forEachIndexed { i, ms ->
                run = if (ms >= MINUTE) run + 1 else 0
                if (run > longest) {
                    longest = run
                    ends = i
                }
            }

            val craze = done.groupBy { it.song to it.day }.values.maxWithOrNull(compareBy<List<One>> { it.size }.thenBy { it.time() })
                ?.takeIf { it.size >= FEWEST_IN_A_DAY }?.let { Craze(songOf(it), it.first().day, it.size) }

            val byMonth = done.groupBy { it.day.monthValue }
            return Recap(
                year, perDay.sum() / MINUTE, perDay.map { it.toFloat() / MINUTE }, start.plusDays(perDay.indices.maxBy { perDay[it] }.toLong()),
                TopArtist(
                    nameOf(star), pictures[plain(artistOf(star.last()))], star.size, theirs.size, star.distinctBy { it.day }.size,
                    // The song of the year has its own page.
                    theirs.firstOrNull { it.id != songs[0].song.id } ?: theirs[0],
                ),
                stars.take(TOP).map(::nameOf), songs,
                if (longest < FEWEST_DAYS) null else Streak(start.plusDays((ends - longest + 1).toLong()), start.plusDays(ends.toLong())),
                perHour.map { it.toFloat() / MINUTE }, craze,
                (1..11).map { month -> byMonth[month]?.let { songOf(ranked(it.groupBy(One::song)).first()) } },
                ranking.map(::songOf).filterNot { it.gone }.distinctBy { it.id }.take(PLAYLIST),
            )
        }

        private const val MINUTE = 60_000L
        private const val TOP = 5
        private const val PLAYLIST = 50
        private const val FEWEST_PLAYS = 50
        private const val FEWEST_IN_A_DAY = 4
        private const val FEWEST_DAYS = 4
    }
}
