package loom.core

import java.io.IOException
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking

class HomeTest {
    private val now = ZonedDateTime.of(2026, 12, 29, 21, 0, 0, 0, ZoneId.of("Europe/Madrid"))

    private fun album(id: String, daysAgo: Long? = null, rating: Int = 0, date: ItemDate? = null) =
        Album(id, "Album $id", played = daysAgo?.let { now.minusDays(it).toInstant().toString() }, userRating = rating, originalReleaseDate = date)

    private fun home(vararg lists: Pair<AlbumList, List<Album>>, library: List<Album> = emptyList(), at: ZonedDateTime = now) =
        Home.of(HomeLists(0, lists.toMap()), library, "me@server", at)

    @Test fun sectionsWithoutMusicAreLeftOut() {
        assertEquals(Home(), home())
        val some = home(AlbumList.Added to listOf(album("1")), AlbumList.MostPlayed to emptyList())
        assertEquals(mapOf(Shelf.Added to listOf(album("1"))), some.shelves)
        assertNull(some.featured)
    }

    @Test fun shelvesKeepTheOrderOfTheDesktop() {
        val all = home(
            AlbumList.Random to listOf(album("r")), AlbumList.Starred to listOf(album("s1"), album("s2")),
            AlbumList.MostPlayed to listOf(album("m")), AlbumList.Added to listOf(album("a")),
        )
        assertEquals(listOf(Shelf.Added, Shelf.MostPlayed, Shelf.Rediscover, Shelf.Random), all.shelves.keys.toList())
    }

    @Test fun aFailedListDoesNotHideTheOthers() = runBlocking {
        val old = HomeLists(1, mapOf(AlbumList.Added to listOf(album("old")), AlbumList.Recent to listOf(album("before"))))
        val (fresh, error) = old.refreshed(today = 2) { list ->
            if (list == AlbumList.Recent || list == AlbumList.Rated) throw IOException("no") else listOf(album(list.type))
        }
        assertNotNull(error)
        assertEquals("newest", fresh.lists.getValue(AlbumList.Added).single().id)
        assertEquals("before", fresh.lists.getValue(AlbumList.Recent).single().id)
        assertNull(fresh.lists[AlbumList.Rated])
    }

    @Test fun randomPicksLastTheWholeDay() = runBlocking {
        var turn = 0
        val ask: suspend (AlbumList) -> List<Album> = { listOf(album("${it.type}${turn}")) }
        fun HomeLists.random() = lists.getValue(AlbumList.Random).single().id
        val first = HomeLists().refreshed(5, ask = ask).first
        turn++
        val later = first.refreshed(5, ask = ask).first
        assertEquals("random0", later.random())
        assertEquals("newest1", later.lists.getValue(AlbumList.Added).single().id)
        assertEquals("random1", later.refreshed(5, all = true, ask = ask).first.random())
        assertEquals("random1", later.refreshed(6, ask = ask).first.random())
        // Without an answer today, the next time asks again.
        val failed = first.refreshed(6) { throw IOException("no") }.first
        assertEquals("random1", failed.refreshed(6, ask = ask).first.random())
    }

    @Test fun featuresAForgottenFavorite() {
        val lists = arrayOf(
            AlbumList.Starred to listOf(album("yesterday", 1), album("old", 40), album("never")),
            AlbumList.Rated to listOf(album("loved", 90, rating = 5), album("unrated", 90)),
            AlbumList.Random to listOf(album("any")),
        )
        val today = home(*lists)
        val shown = today.shelves.getValue(Shelf.Rediscover).map { it.id } + today.featured!!.id
        assertEquals(setOf("old", "never", "loved"), shown.toSet())
        assertEquals(3, shown.size)
        assertEquals(today.featured, home(*lists, at = now.minusHours(12)).featured)
        val week = (0L..6).map { home(*lists, at = now.plusDays(it)).featured!!.id }
        assertTrue(week.toSet().size > 1, "$week")
    }

    @Test fun featuresAnythingWhenNothingIsForgotten() {
        val today = home(AlbumList.Starred to listOf(album("fresh", 2)), AlbumList.Random to listOf(album("any")))
        assertEquals("any", today.featured?.id)
        assertNull(today.shelves[Shelf.Rediscover])
    }

    /** Some servers list what was played lately but not when. */
    @Test fun whatWasPlayedLatelyIsNotForgotten() {
        val today = home(
            AlbumList.Starred to listOf(album("lately"), album("a"), album("b"), album("old", 60)),
            AlbumList.Recent to listOf(album("lately"), album("old", 60)),
        )
        assertEquals(setOf("a", "b", "old"), (today.shelves.getValue(Shelf.Rediscover) + today.featured!!).map { it.id }.toSet())
    }

    @Test fun lastPlayedFirst() {
        val recent = (1L..9).map { album("$it", 10 - it) } + album("unknown")
        assertEquals(listOf("9", "8", "7", "6", "5", "4", "3"), home(AlbumList.Recent to recent).recent.map { it.id })
    }

    @Test fun anniversaries() {
        val library = listOf(
            album("b", date = ItemDate(1996, 12, 29)), album("a", date = ItemDate(2025, 12, 29)), album("today", date = ItemDate(2026, 12, 29)),
            album("eve", date = ItemDate(1996, 12, 28)), album("year", date = ItemDate(1996)), album("none"),
        )
        assertEquals(listOf("a" to 1, "b" to 30), home(library = library).onThisDay.map { it.album.id to it.years })
        assertNull(ItemDate(2000, 2, 29).yearsAgo(LocalDate.of(2026, 2, 28)))
    }

    @Test fun greetings() = assertEquals(
        listOf("Good evening", "Good morning", "Good morning", "Good afternoon", "Good afternoon", "Good evening"),
        listOf(4, 5, 11, 12, 17, 18).map(::greeting),
    )

    @Test fun howLongAgo() {
        fun at(time: ZonedDateTime) = ago(time.toInstant(), now)
        assertEquals(
            listOf("NOW", "5M AGO", "3H AGO", "YESTERDAY", "FRI", "DEC 1", "DEC 29 2025"),
            listOf(
                now.minusSeconds(20), now.minusMinutes(5), now.minusHours(3), now.minusHours(22), now.minusDays(4), now.minusDays(28), now.minusYears(1),
            ).map(::at),
        )
        assertNull(Album("1", played = "last tuesday").playedAt)
        assertNotNull(Album("1", played = "2026-12-04T21:14:03+01:00").playedAt)
    }
}
