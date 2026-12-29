package bloom.core

import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class RecapTest {
    private val zone = ZoneId.of("Europe/Madrid")

    private fun play(title: String, artist: String?, at: LocalDateTime, id: String = title, done: Boolean = true, ms: Long = 180_000) =
        PlayRecord(id, title, artist, started = at.atZone(zone).toInstant().toEpochMilli(), listened = ms, done = done, length = 180_000, cover = "c-$id")

    private fun day(month: Int, day: Int, hour: Int = 23, minute: Int = 0) = LocalDateTime.of(2027, month, day, hour, minute)

    /** Ten days in March, one song after another, with "One" twice each day. */
    private val march = (1..10).flatMap { d ->
        listOf("One", "Two", "One", "Three", "Four", "Five").mapIndexed { i, t -> play(t, if (t == "Five") "Rosa, Leo" else "Mora", day(3, d, minute = i * 5)) }
    }

    private fun recap(plays: List<PlayRecord>, catalog: Catalog = Catalog()) = Recap.of(2027, plays, catalog, zone)

    @Test
    fun countsTheYear() {
        val r = assertNotNull(recap(march))
        assertEquals(180, r.minutes)
        assertEquals(334, r.days.size)
        assertEquals("One" to 20, r.songs[0].song.title to r.songs[0].plays)
        assertEquals(listOf("Mora", "Rosa"), r.artists)
        assertEquals(listOf(50, 4, 10), listOf(r.artist.plays, r.artist.songs, r.artist.days))
        assertEquals(180f, r.hours[23])
        assertEquals(Recap.Streak(LocalDate.of(2027, 3, 1), LocalDate.of(2027, 3, 10)), r.streak)
        assertEquals("One", r.months[2]?.title)
        assertEquals(1, r.months.count { it != null })
        assertNull(r.craze)
        assertEquals(emptyList(), r.playlist)
    }

    @Test
    fun onlyThisYearUpToNovember() {
        val outside = listOf(day(12, 1, 0), day(1, 1, 0).minusSeconds(1), day(1, 1, 0).minusYears(3)).flatMap { at -> List(30) { play("Other", "X", at.plusNanos(it * 1_000_000L)) } }
        assertEquals("One", recap(march + outside.filter { it.started !in march.map(PlayRecord::started) })!!.songs[0].song.title)
        assertEquals(60 * 3L + 6, recap(march + play("In", "X", day(1, 1, 0)) + play("In", "X", day(11, 30, 23, 59)))!!.minutes)
    }

    @Test
    fun tooLittleIsNothing() {
        assertNull(recap(emptyList()))
        assertNull(recap(march.take(20)))
        assertNull(recap(List(80) { play("Same", "Mora", day(5, 1, 0).plusMinutes(it * 4L)) }))
        assertNull(recap(march.map { it.copy(done = false) }))
        assertNull(recap(march.map { it.copy(artist = null) }))
    }

    @Test
    fun aNewIdIsTheSameSong() {
        val moved = march.mapIndexed { i, p -> if (i % 2 == 0) p.copy(song = p.song + "-old") else p }
        val catalog = Catalog(
            listOf(Song("new", "One", "Mora", coverArt = "now", duration = 180), Song("Two", "Another", "Mora")),
            artists = listOf(Artist("a", "MORA", "photo")),
        )
        val r = recap(moved, catalog)!!
        assertEquals(20, r.songs[0].plays)
        assertEquals("now", r.songs[0].song.coverArt)
        // An id given to another song since then does not count.
        assertEquals("Two", r.songs.first { it.song.id == "Two" }.song.title)
        assertEquals("MORA" to "photo", r.artist.name to r.artist.picture)
        assertEquals(listOf("new"), r.playlist.map { it.id })
    }

    @Test
    fun aNameWithACommaStaysWhole() {
        val plays = march.map { it.copy(artist = "Tyler, The Creator") }
        assertEquals("Tyler", recap(plays)!!.artist.name)
        assertEquals("Tyler, The Creator", recap(plays, Catalog(artists = listOf(Artist("t", "Tyler, The Creator"))))!!.artist.name)
    }

    @Test
    fun crazes() {
        val craze = (0..6).map { play("Two", "Mora", day(6, 3, 10).plusMinutes(it * 4L)) }
        val r = recap(march + craze)!!
        assertEquals(Triple("Two", LocalDate.of(2027, 6, 3), 7), r.craze!!.let { Triple(it.song.title, it.on, it.times) })
    }

    @Test
    fun onlyInEarlyDecember() {
        assertNull(Recap.yearOn(LocalDate.of(2027, 11, 30)))
        assertEquals(2027, Recap.yearOn(LocalDate.of(2027, 12, 1)))
        assertEquals(2028, Recap.yearOn(LocalDate.of(2028, 12, 14)))
        assertNull(Recap.yearOn(LocalDate.of(2027, 12, 15)))
    }

    /** Leap years and more than one lifetime of listening in a year. */
    @Test
    fun aBigLeapYear() {
        val start = LocalDate.of(2028, 1, 1).atStartOfDay()
        val plays = List(54_000) { play("S${it * 7919 % 900}", "A${it % 90}", start.plusMinutes(it * 9L)) }
        val r = Recap.of(2028, plays, Catalog(), zone)!!
        assertEquals(335, r.days.size)
        assertEquals(335, r.streak!!.days)
    }
}
