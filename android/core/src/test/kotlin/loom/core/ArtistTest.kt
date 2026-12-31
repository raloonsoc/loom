package loom.core

import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.OkHttpClient

/** The same rules, with the same cases, as in the iPhone app. */
class ArtistTest {
    private val server = MockWebServer().apply { start() }
    private val client = SubsonicClient(OkHttpClient(), server.url("/music/"), "me", { "secret" })

    @AfterTest fun stop() = server.close()

    private fun ok(body: String) = server.enqueue(MockResponse(body = """{"subsonic-response":{"status":"ok",$body}}"""))
    private fun refuse() = server.enqueue(MockResponse(404, body = "nope"))
    private fun album(id: String, year: Int?, cover: String? = null) = Album(id, id, year = year, coverArt = cover)

    @Test fun onlySimilarArtistsOfTheLibraryAreShown() = runBlocking {
        ok(
            """"artistInfo2":{"biography":"A band.","similarArtist":[{"id":"","name":"Ghost"},{"id":"ytart:1","name":"Out"},""" +
                """{"name":"Nobody"},{"id":"b","name":"Ben","coverArt":"ar-b"}]}""",
        )
        val info = client.artistInfo("a")
        assertEquals("A band.", info.text)
        assertEquals(listOf("Ben" to "ar-b"), info.similar.map { it.name to it.coverArt })
        val url = server.takeRequest().url
        assertEquals("/music/rest/getArtistInfo2", url.encodedPath)
        assertEquals("a", url.queryParameter("id"))
    }

    @Test fun aServerThatKnowsNothingOfAnArtistIsNotAnError() = runBlocking {
        ok(""""artistInfo2":{"biography":"  ","smallImageUrl":""}""")
        assertEquals(ArtistInfo(), client.artistInfo("a"))
        refuse()
        assertEquals(ArtistInfo(), client.artistInfo("a"))
        refuse()
        assertTrue(client.mixOfArtist("a", 50).isEmpty())
    }

    @Test fun aMixOnlyHasSongsOfTheLibrary() = runBlocking {
        ok(""""similarSongs2":{"song":[{"id":"yt:1"},{"id":"in","title":"In"}]}""")
        assertEquals(listOf("in"), client.mixOfArtist("a", 50).map { it.id })
        val url = server.takeRequest().url
        assertEquals("/music/rest/getSimilarSongs2", url.encodedPath)
        assertEquals(listOf("a", "50"), listOf(url.queryParameter("id"), url.queryParameter("count")))
    }

    @Test fun theTextHasNoTraceOfTheWeb() {
        val texts = mapOf(
            "A singer. <a target='_blank' href=\"https://www.last.fm/music/X\">Read more on Last.fm</a>" to "A singer.",
            "Rock &amp; roll &#8211; caf&eacute; &#x2764;" to "Rock & roll – café ❤",
            "One<br/>two\n\n three" to "One two three",
            "AT&T; 3 & 4 &unknown; &" to "AT&T; 3 & 4 &unknown; &",
            "Broken &#99999999; &#xD800;" to "Broken &#99999999; &#xD800;",
            "<a href='x'>Read more on Last.fm</a>" to "",
        )
        assertEquals(texts.values.toList(), texts.keys.map(::plainText))
    }

    @Test fun theNewestReleasesComeFirstAndThoseWithoutYearLast() {
        val artist = Artist("a", "Ana", album = listOf(album("old", 1999), album("unknown", null), album("new", 2026), album("same", 1999), album("zero", 0)))
        assertEquals(listOf("new", "old", "same", "unknown", "zero"), artist.newestFirst.map { it.id })
    }

    @Test fun anArtistWithoutPhotoHasTheCoverOfTheirNewestAlbum() {
        val artist = Artist("a", "Ana")
        assertNull(artist.picture)
        val old = artist.copy(album = listOf(album("old", 1999, "al-old"), album("bare", 2026)))
        assertEquals("al-old", old.picture)
        val new = old.copy(album = old.album + album("new", 2020, "al-new"))
        assertEquals("al-new", new.picture)
        assertEquals("ar-a", new.copy(coverArt = "ar-a").picture)
    }

    @Test fun aReleaseIsWhatTheServerCallsIt() {
        val types = mapOf(
            listOf("Album") to Release.Album, emptyList<String>() to Release.Album, listOf("Single") to Release.Single, listOf("EP") to Release.Ep,
            listOf("EP", "Live") to Release.Ep, listOf("Album", "single") to Release.Single,
        )
        val albums = types.keys.map { Album("x", releaseTypes = it) }
        assertEquals(types.values.toList(), albums.map { it.release })
        assertEquals(types.values.map { it != Release.Album }, albums.map { it.short })
    }

    @Test fun whatAnArtistHasIsCounted() {
        fun says(vararg types: String) = Artist("a", album = types.mapIndexed { i, type -> Album("$i", releaseTypes = listOf(type)) }).releases
        assertEquals("2 albums · 5 singles & EPs", says("album", "album", "single", "single", "ep", "ep", "ep"))
        assertEquals("1 album · 1 single", says("album", "single"))
        assertEquals("2 EPs", says("ep", "ep"))
        assertEquals("", says())
    }
}
