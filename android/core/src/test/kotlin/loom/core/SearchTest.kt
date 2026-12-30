package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class SearchTest {
    private val songs = listOf(
        Song("lindor", "LINDOR", "Mora", "MICRODOSIS"),
        Song("ia", "IA", "Clarent", "IA - Single", displayArtist = "Clarent, Mora"),
        Song("diablo", "Diablo", "Rosalía", "MOTOMAMI"),
        Song("despecha", "Despechá", "ROSALÍA", "MOTOMAMI +"),
        Song("sumisa", "SUMISA", "Lucho RK", "SORDO DE UN PIE"),
        Song("bzrp", "Quevedo: Bzrp Music Sessions, Vol. 52", "Bizarrap", "Single", displayArtist = "Bizarrap & Quevedo"),
        Song("gente", "Mi Gente", "J Balvin", "Vibras", displayArtist = "J Balvin, Willy William"),
        Song("ddu", "Ddu-Du Ddu-Du", "BLACKPINK", "Square Up"),
        Song("cant", "Can’t Stop", "Red Hot Chili Peppers", "By the Way"),
        Song("asap", "Praise the Lord", "A\$AP Rocky", "Testing"),
        Song("mia", "Paper Planes", "M.I.A.", "Kala"),
        Song("nina", "Niña", "Morat", "Balas Perdidas"),
        Song("remix", "Relación (Remix) [feat. ROSALÍA & Farruko]", "Sech", "1 of 1"),
        Song("diana", "Diana", "Paul Anka", "Oldies"),
    )
    private val index = songIndex(songs)
    private fun first(query: String) = index.find(query).firstOrNull()?.item?.id
    private fun all(query: String) = index.find(query).map { it.item.id }.toSet()

    @Test fun titleAndArtistInAnyOrder() {
        for (query in listOf("IA mora", "mora ia", "ia clarent", "clarent mora ia", "ia - mora", "IA de Mora", "ia clarent y mora", "ia ft. mora", " ia  mor"))
            assertEquals("ia", first(query), query)
        assertEquals(setOf("ia"), all("ia mora"))
        assertEquals("sumisa", first("lucho sumisa"))
        assertEquals("sumisa", first("rk sordo"))
    }

    @Test fun exactTitlesComeFirst() {
        assertEquals("ia", first("ia"))
        assertEquals(setOf("lindor", "ia", "nina"), all("mora"))
        assertEquals("nina", index.find("mora").last().item.id)
    }

    @Test fun accentsCapitalsAndSymbols() {
        for ((query, id) in listOf(
            "despecha rosalia" to "despecha", "DESPECHÁ" to "despecha", "nina" to "nina", "niña morat" to "nina",
            "cant stop" to "cant", "can't stop" to "cant", "asap rocky" to "asap", "a\$ap" to "asap", "mia paper" to "mia", "m.i.a." to "mia",
            "ddu du" to "ddu", "relacion rosalia" to "remix", "quevedo 52" to "bzrp", "bizarrap vol 52" to "bzrp",
        )) assertEquals(id, first(query), query)
    }

    @Test fun wordsWrittenTogetherOrApart() {
        assertEquals("gente", first("migente"))
        assertEquals("ddu", first("black pink"))
        assertEquals("ddu", first("dududdu"))
    }

    @Test fun slipsOnlyWhenNothingElseIsFound() {
        assertEquals("despecha", first("despcha"))
        assertEquals("ia", first("ia claretn"))
        assertEquals("bzrp", first("bizzarap quevedo"))
        assertEquals("diablo", first("diabol rosalia"))
        assertEquals(setOf("diana"), all("diana"))
        assertTrue(all("zzzz").isEmpty() && all("ia rosalia xyz").isEmpty() && all("  -  ").isEmpty())
        assertFalse(alike("mora", "ia") || alike("ia", "io"))
    }

    @Test fun catalogKeepsWhatTheServerAddsButNotRepeated() {
        val found = CatalogIndex(Catalog(songs, listOf(Album("a", "IA - Single", "Clarent")), listOf(Artist("m", "Mora")))).find("ia mora")
        assertTrue(found.songsFirst)
        val more = SearchResult(song = listOf(Song("2", "AURORA", "Mora"), songs[1]))
        assertEquals(listOf("ia", "2"), found.plus(more).result.song.map { it.id })
        val inside = CatalogIndex(Catalog(songs))
        val server = SearchResult(song = listOf(songs[2], Song("new", "IA 2", "Mora")))
        assertEquals(listOf("ia", "new"), inside.add(inside.find("ia"), server).result.song.map { it.id })
        assertEquals(listOf("diablo", "new"), inside.add(inside.find("qqqq"), server).result.song.map { it.id })
        assertFalse(CatalogIndex(Catalog(songs, emptyList(), listOf(Artist("m", "Mora")))).find("mora").songsFirst)
    }

    @Test fun theBestResultIsTheOneThatFitsMost() {
        val nora = Artist("n", "Nora Lind")
        val orchard = Album("o", "Orchard", "Nora Lind")
        val salt = Song("s", "Salt", "Nora Lind", "Orchard")
        val all = SearchResult(listOf(nora), listOf(orchard), listOf(salt))
        for ((query, top) in listOf(
            "nora lind" to Top.OfArtist(nora), "orchard" to Top.OfAlbum(orchard), "salt" to Top.OfSong(salt),
            "nora orchard" to Top.OfAlbum(orchard), "salt nora" to Top.OfSong(salt), "slat" to Top.OfSong(salt),
        )) assertEquals(top, all.top(query), query)
        // Whoever has just that name goes before what is called like them.
        val named = SearchResult(listOf(nora), listOf(Album("a", "Nora Lind", "Nora Lind")), listOf(Song("t", "Nora Lind", "Nora Lind")))
        assertEquals(Top.OfArtist(nora), named.top("nora lind"))
        // The server may find things by something that is not shown.
        assertEquals(null, all.top("zzzz"))
        assertEquals(null, SearchResult().top("salt"))
    }

    @Test fun aSingleIsFoundByItsNameAlone() {
        val single = Album("i", "IA - Single", "Clarent")
        assertEquals(Top.OfAlbum(single), SearchResult(album = listOf(Album("j", "IA Mix", "Clarent"), single)).top("ia"))
    }

    @Test fun everyAlbumOfAnArtistIsFound() {
        val many = CatalogIndex(Catalog(albums = List(40) { Album("$it", "Volume $it", "Mora") }))
        assertEquals(40, many.find("mora").result.album.size)
    }

    @Test fun staysFastWithALargeLibrary() {
        val many = songIndex(List(20_000) { songs[it % songs.size].copy(id = "$it") })
        many.find("ia mora")
        val start = System.nanoTime()
        many.find("bizzarap quevedo")
        assertTrue((System.nanoTime() - start) / 1_000_000 < 1500)
    }
}
