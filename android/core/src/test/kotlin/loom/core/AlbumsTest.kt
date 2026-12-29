package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals

class AlbumsTest {
    private fun album(id: String, artist: String, name: String = "ESTRELLA", year: Int? = 2024, count: Int = 1) =
        Album(id, name, artist, songCount = count, duration = count * 100, year = year)

    private val split = listOf(
        album("1", "Mora & Yandel"), album("2", "Mora & Arcángel"), album("x", "Kaowin", "Estrella"),
        album("3", "Mora", count = 8), album("4", "Mora & RaiNao", year = null),
    )

    @Test fun onePerAlbumWhoeverSingsInIt() {
        val joined = split.joined()
        assertEquals(listOf("3", "x"), joined.map { it.id })
        val whole = joined[0]
        assertEquals(listOf("3", "1", "2", "4"), whole.parts)
        assertEquals("Mora", whole.artist)
        assertEquals(11, whole.songCount)
        assertEquals("3", split.reversed().joined().first().id)
        assertEquals(joined, joined.joined())
    }

    @Test fun aSplitAlbumWasPlayedWhenItsLastPartWas() {
        val (a, b) = split
        val whole = listOf(a.copy(played = "2026-01-02T00:00:00Z", userRating = 2), b.copy(played = "2026-03-04T00:00:00Z", originalReleaseDate = ItemDate(2024))).joined().single()
        assertEquals(Triple("2026-03-04T00:00:00Z", 2, ItemDate(2024)), Triple(whole.played, whole.userRating, whole.originalReleaseDate))
    }

    @Test fun decadesFromTheLastToTheFirst() {
        val years = listOf(1999, 2020, null, 2000, 0, 2029, 1990)
        assertEquals(listOf(DecadeCount(2020, 2), DecadeCount(2000, 1), DecadeCount(1990, 2)), years.mapIndexed { i, year -> album("$i", "A", year = year) }.decades())
    }

    @Test fun namedAfterTheArtistTheyShare() {
        assertEquals("Mora", split.take(2).joined().single().artist)
        assertEquals("Tyler, The Creator", listOf(album("1", "Tyler, The Creator & A"), album("2", "Tyler, The Creator & B")).joined().single().artist)
    }

    @Test fun differentAlbumsStayApart() {
        fun apart(vararg albums: Album) = assertEquals(albums.toList(), albums.toList().joined())
        apart(album("1", "Weezer", "Weezer", 1994), album("2", "Weezer", "Weezer", 2001))
        apart(album("1", "Mora"), album("2", "Mora"))
        apart(album("1", "Mora"), album("2", "Mora & Yandel", year = 2020))
        apart(album("1", "Mora"), album("2", "Kaowin"))
        apart(album("1", ""), album("2", ""))
        apart(album("1", "Mora").copy(releaseTypes = listOf("Album")), album("2", "Mora & Yandel").copy(releaseTypes = listOf("Single")))
    }

    @Test fun songsOfEveryPartInOrderAndOnce() {
        val one = album("1", "Mora").copy(song = listOf(Song("a", "Uno", track = 1), Song("c", "Tres", track = 3)))
        val two = album("2", "Mora & Yandel").copy(song = listOf(Song("b", "Dos", track = 2), Song("c", "Tres", track = 3)))
        val three = album("3", "Mora & SAIKO").copy(song = listOf(Song("d", "CUATRO", track = 4)))
        val whole = wholeAlbum(listOf(three, one, two))
        assertEquals(listOf("a", "b", "c", "d"), whole.song.map { it.id })
        assertEquals(one, wholeAlbum(listOf(one)))
    }

    @Test fun foundByAnyoneInIt() {
        val index = CatalogIndex(Catalog(albums = split))
        for (query in listOf("estrella mora", "estrella yandel", "rainao")) assertEquals("3", index.find(query).result.album.first().id, query)
        assertEquals(2, index.find("estrella").result.album.size)
        assertEquals(setOf("1", "2", "3", "4"), index.parts.keys)
        assertEquals(2, index.add(index.find("estrella"), SearchResult(album = split)).result.album.size)
        assertEquals(2, Found().plus(SearchResult(album = split)).result.album.size)
    }

    @Test fun everyListOfAlbumsIsKeptUnderItsOwnName() {
        val sources = AlbumList.entries.map(AlbumSource::Sorted) + listOf("R&B", "R/B", "발라드", "트로트", "1990").map(AlbumSource::Genre) + AlbumSource.Decade(1990)
        val keys = sources.map { it.key }
        assertEquals(keys.size, keys.toSet().size)
        assertEquals(emptyList(), keys.filterNot { it.matches(Regex("[A-Za-z0-9_-]{1,100}")) })
    }
}
