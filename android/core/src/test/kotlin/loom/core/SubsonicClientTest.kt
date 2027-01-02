package loom.core

import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient

class SubsonicClientTest {
    private val server = MockWebServer().apply { start() }
    private val client = SubsonicClient(OkHttpClient(), server.url("/music/"), "me", { "secret" })

    @AfterTest fun stop() = server.close()

    private fun answer(body: String, code: Int = 200) = server.enqueue(MockResponse(code, body = body))
    private fun ok(body: String) = answer("""{"subsonic-response":{"status":"ok",$body}}""")

    @Test fun nullListsAreEmpty() = runBlocking {
        ok(""""searchResult3":{"artist":null,"album":null,"song":[{"id":"1","title":"T","album":"Singles","duration":null}]}""")
        val result = client.search("x y")
        assertTrue(result.artist.isEmpty())
        assertEquals("Singles", result.song.single().album)
        val url = server.takeRequest().url
        assertEquals("/music/rest/search3", url.encodedPath)
        assertEquals("x y", url.queryParameter("query"))
        assertNull(url.queryParameter("p"))
    }

    @Test fun qualityOfTheFile() = runBlocking {
        ok(""""searchResult3":{"song":[{"id":"1","suffix":"flac","bitRate":2800,"bitDepth":24,"samplingRate":96000},{"id":"2","suffix":"mp3","bitRate":null}]}""")
        val (known, unknown) = client.search("x").song
        assertEquals(listOf<Int?>(2800, 24, 96_000), listOf(known.bitRate, known.bitDepth, known.samplingRate))
        assertEquals(listOf<Int?>(null, null, null), listOf(unknown.bitRate, unknown.bitDepth, unknown.samplingRate))
    }

    @Test fun givingUpIsNotAnError() = runBlocking {
        val body = """{"subsonic-response":{"status":"ok","searchResult3":{}}}"""
        repeat(2) { server.enqueue(MockResponse.Builder().body(body).headersDelay(300, TimeUnit.MILLISECONDS).bodyDelay(100, TimeUnit.MILLISECONDS).build()) }
        client.search("warm")
        var error: Throwable? = null
        val search = launch { try { client.search("abc") } catch (problem: Throwable) { error = problem } }
        delay(150)
        search.cancelAndJoin()
        assertTrue(error is CancellationException, "$error")
    }

    @Test fun historyCopy() = runBlocking {
        val play = PlayRecord("1", "T", started = 5, listened = 9, done = true)
        answer("""{"ok":true,"added":1,"next":3}""")
        assertEquals(3, client.savePlays(listOf(play))?.next)
        val sent = server.takeRequest()
        assertEquals("/music/hub/api/history", sent.url.encodedPath)
        assertEquals("me", sent.url.queryParameter("u"))
        assertEquals(listOf(play), LoomJson.decodeFromString<PlayPage>(sent.body!!.utf8()).plays)
        // Servers without it say no, or show their web page.
        answer("nope", 404)
        assertNull(client.savedPlays(0))
        answer("<html></html>")
        assertNull(client.savedPlays(0))
    }

    private val mixed = """[{"id":"yt:1","title":"Out"},{"id":"in","title":"In","albumId":"ytalb:1","artistId":"ytart:1"}]"""

    @Test fun onlyTheLibraryIsShown() = runBlocking {
        val found = """"artist":[{"id":"ytart:1"},{"id":"a"}],"album":[{"id":"ytalb:1"},{"id":"b"}],"song":$mixed"""
        ok(""""searchResult3":{$found}""")
        ok(""""starred2":{$found}""")
        for (result in listOf(client.search("x"), client.starred())) {
            assertEquals(listOf("a", "b", "in"), listOf(result.artist.single().id, result.album.single().id, result.song.single().id))
            assertEquals(listOf(null, null), result.song.single().let { listOf(it.albumPage, it.artistPage) })
        }
        ok(""""album":{"id":"b","song":$mixed}""")
        assertEquals(listOf("in"), client.album("b").song.map { it.id })
        ok(""""artist":{"id":"a","album":[{"id":"ytalb:1"},{"id":"b"}]}""")
        assertEquals(listOf("b"), client.artist("a").album.map { it.id })
        ok(""""topSongs":{"song":$mixed}""")
        assertEquals(listOf("in"), client.topSongs("Ana", 5).map { it.id })
        ok(""""playlist":{"id":"p","entry":$mixed}""")
        assertEquals(listOf("in"), client.playlist("p").entry.map { it.id })
        answer("nope", 404)
        assertTrue(client.topSongs("Ana", 5).isEmpty())
    }

    @Test fun aSavedQueueLosesItsPlaceWithItsSong() = runBlocking {
        ok(""""playQueue":{"current":"yt:1","position":9000,"entry":$mixed}""")
        ok(""""playQueue":{"current":"in","position":9000,"entry":$mixed}""")
        assertEquals(listOf(0L, 9000L), List(2) { client.playQueue()!! }.onEach { assertEquals(listOf("in"), it.entry.map(Song::id)) }.map { it.position })
        ok(""""playQueue":{"current":"yt:1","entry":[{"id":"yt:1"}]}""")
        assertNull(client.playQueue())
    }

    @Test fun theRightSongLeavesAPlaylist() = runBlocking {
        val entries = """"playlist":{"id":"p","entry":[{"id":"yt:1"},{"id":"a"},{"id":"b"},{"id":"yt:2"},{"id":"a"}]}"""
        suspend fun removed(song: String, index: Int): String? {
            ok(entries)
            ok(""""x":1""")
            client.removeFromPlaylist("p", song, index)
            server.takeRequest()
            return server.takeRequest().url.queryParameter("songIndexToRemove")
        }
        assertEquals("4", removed("a", 2))
        assertEquals("2", removed("b", 1))
        assertEquals("1", removed("a", 7))
    }

    private fun servePlaylist() {
        ok(""""playlist":{"id":"p","entry":[{"id":"yt:1"},{"id":"a"},{"id":"b"},{"id":"yt:2"},{"id":"a"},{"id":"c"}]}""")
        ok(""""playlist":{"id":"p"}""")
    }

    @Test fun aSongMovesAndWhatIsNotShownStaysInItsPlace() = runBlocking {
        val moves = mapOf(
            (0 to 3) to listOf("yt:1", "b", "a", "yt:2", "c", "a"), (3 to 0) to listOf("yt:1", "c", "a", "yt:2", "b", "a"),
            (1 to 2) to listOf("yt:1", "a", "a", "yt:2", "b", "c"),
        )
        for ((move, sent) in moves) {
            servePlaylist()
            client.moveInPlaylist("p", listOf("a", "b", "a", "c"), move.first, move.second)
            server.takeRequest()
            val url = server.takeRequest().url
            assertEquals("/music/rest/createPlaylist", url.encodedPath)
            assertEquals(listOf("p", null), listOf(url.queryParameter("playlistId"), url.queryParameter("name")))
            assertEquals(sent, url.queryParameterValues("songId"))
        }
    }

    @Test fun nothingMovesInAPlaylistThatIsNoLongerLikeThat() = runBlocking {
        for (seen in listOf(listOf("a", "b", "c"), listOf("a", "b", "a", "c", "d"), listOf("b", "a", "a", "c"))) {
            ok(""""playlist":{"id":"p","entry":[{"id":"yt:1"},{"id":"a"},{"id":"b"},{"id":"yt:2"},{"id":"a"},{"id":"c"}]}""")
            assertFailsWith<ServerException> { client.moveInPlaylist("p", seen, 0, 1) }
        }
        assertEquals(3, server.requestCount)
    }

    @Test fun theWholeLibraryIsReadPastWhatIsLeftOut() = runBlocking {
        ok(""""searchResult3":{"song":$mixed}""")
        ok(""""searchResult3":{"song":[{"id":"last"}]}""")
        assertEquals(listOf("in", "last"), client.allSongs(most = 100, page = 2).map { it.id })
        assertEquals(listOf("0", "2"), List(2) { server.takeRequest().url.queryParameter("songOffset") })
    }

    @Test fun nothingElseIsAskedFor() {
        val url = client.streamUrl("1", 0)
        assertEquals(listOf("id"), url.toHttpUrl().queryParameterNames.toList() - setOf("u", "t", "s", "v", "c"))
    }

    @Test fun aConvertedSongSaysItsFormatAndItsSize() {
        val url = client.convertedUrl("1", 256).toHttpUrl()
        assertEquals(listOf("1", "mp3", "256"), listOf("id", "format", "maxBitRate").map(url::queryParameter))
    }

    @Test fun serverErrorsKeepTheirMessage() = runBlocking<Unit> {
        answer("""{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}}""")
        val error = assertFailsWith<ServerException> { client.ping() }
        assertTrue(error.badLogin)
        answer("<html>hello</html>")
        assertFailsWith<ServerException> { client.ping() }
        answer("oops", 502)
        assertFailsWith<IOException> { client.ping() }
    }

    @Test fun longListsGoInTheBody() = runBlocking {
        ok(""""x":1""")
        client.savePlayQueue(PlayQueue.of((1..500).map { Song("id$it") }, 2), 1500)
        val request = server.takeRequest()
        assertEquals("POST", request.method)
        val sent = request.body!!.utf8()
        assertTrue("id=id500" in sent && "current=id3" in sent)
        assertNull(request.url.query)
    }

    @Test fun albumPagesGoOnFromWhatTheServerCounted() = runBlocking {
        ok(""""albumList2":{"album":[{"id":"1"},{"id":"ytalb:2"}]}""")
        val page = client.albumPage(AlbumSource.Sorted(AlbumList.Added), 2, 4)
        assertEquals(listOf("1"), page.albums.map { it.id })
        assertEquals(6, page.next)
        val url = server.takeRequest().url
        assertEquals("newest" to "4", url.queryParameter("type") to url.queryParameter("offset"))
        ok(""""albumList2":{"album":[{"id":"3"}]}""")
        assertNull(client.albumPage(AlbumSource.Sorted(AlbumList.Added), 2, 6).next)
    }

    @Test fun albumsOfAGenreOrADecade() = runBlocking {
        repeat(2) { ok(""""albumList2":{}""") }
        client.albumPage(AlbumSource.Genre("R&B"), 5)
        client.albumPage(AlbumSource.Decade(1990), 5)
        val (genre, decade) = List(2) { server.takeRequest().url }
        assertEquals("byGenre" to "R&B", genre.queryParameter("type") to genre.queryParameter("genre"))
        assertEquals(listOf("byYear", "1990", "1999"), listOf("type", "fromYear", "toYear").map(decade::queryParameter))
    }

    @Test fun genresWithoutANameAreLeftOut() = runBlocking {
        ok(""""genres":{"genre":[{"value":"K-Pop","albumCount":3,"songCount":9},{"value":""}]}""")
        assertEquals(listOf(Genre("K-Pop", 3, 9)), client.genres())
    }

    @Test fun foldersHaveFoldersAndSongs() = runBlocking {
        ok(""""indexes":{"index":[{"name":"A","artist":[{"id":1,"name":"ABBA"}]}],"child":[{"id":"9","title":"Loose","isDir":false}]}""")
        val root = client.folderIndex()
        assertEquals(listOf(Folder("1", "ABBA")) to listOf("Loose"), root.folders to root.songs.map { it.title })
        ok(""""directory":{"id":"1","child":[{"id":"2","title":"Gold","isDir":true},{"id":"3","title":"SOS","isDir":false,"duration":200},
            {"id":"4","title":"Clip","isDir":false,"isVideo":true},{"id":"yt:5","title":"Else","isDir":false}]}""")
        val inside = client.folder("1")
        assertEquals(listOf(Folder("2", "Gold")) to listOf("SOS"), inside.folders to inside.songs.map { it.title })
        server.takeRequest()
        val url = server.takeRequest().url
        assertEquals("/music/rest/getMusicDirectory" to "1", url.encodedPath to url.queryParameter("id"))
    }

    private fun failed(code: Int = 0) = answer("""{"subsonic-response":{"status":"failed","error":{"code":$code,"message":"not implemented"}}}""")

    @Test fun sectionsAreOnlyOfferedWhenTheServerHasThem() = runBlocking {
        val answers = mapOf(
            LibrarySection.Folders to """"indexes":{"index":[]}""",
            LibrarySection.Radio to """"internetRadioStations":{}""",
            LibrarySection.Podcasts to """"podcasts":{}""",
        )
        assertEquals(answers.keys, LibrarySection.optional)
        for ((section, body) in answers) {
            ok(body)
            failed()
            answer("nope", 501)
            assertEquals(listOf(true, false, false), List(3) { section in LibrarySection.offered(listOf(section).filter { client.has(it) }.toSet()) }, "$section")
        }
        assertEquals(LibrarySection.entries - answers.keys, LibrarySection.offered(emptySet()))
        assertEquals(LibrarySection.entries, LibrarySection.offered(answers.keys))
        assertTrue("Downloads" in LibrarySection.offered(emptySet()).map { it.name })
    }

    @Test fun stationsThatCannotBePlayedAreLeftOut() = runBlocking {
        ok(
            """"internetRadioStations":{"internetRadioStation":[
            {"id":7,"name":"Jazz FM","streamUrl":" https://ice.example.com/jazz.pls ","homePageUrl":"https://jazz.example.com"},
            {"id":"b","name":"Broken","streamUrl":"rtsp://old.example.com/live"},{"id":"c","name":"Nothing"}]}""",
        )
        val station = client.stations().single()
        assertEquals("Jazz FM" to "https://ice.example.com/jazz.pls", station.title to station.stream)
        assertTrue(station.live)
        // A song could have the same id.
        assertFalse(station.id == "7")
    }

    @Test fun aStationIsNeverToldToTheServer() = runBlocking {
        val station = Song("station:1", "Jazz FM", stream = "https://ice.example.com/jazz")
        client.scrobble(station, 5, submission = false)
        client.scrobble(station, 5, submission = true)
        client.savePlayQueue(PlayQueue.of(listOf(station, Song("1"))), 1500)
        assertEquals(0, server.requestCount)

        ok(""""x":1""")
        client.savePlayQueue(PlayQueue.of(listOf(Song("1"), station, Song("2"))), 1500)
        assertEquals(listOf<String?>("1", "2"), server.takeRequest().url.queryParameterValues("id"))
        ok(""""x":1""")
        client.scrobble(Song("1"), 5, submission = true)
        assertEquals("1", server.takeRequest().url.queryParameter("id"))
    }

    @Test fun episodesComeNewestFirstAndOnlyPlayOnceDownloaded() = runBlocking {
        ok(
            """"podcasts":{"channel":[{"id":"ch","title":"Tech Talk","coverArt":"pc","episode":[
            {"id":"old","streamId":"so-old","title":"Episode 1","publishDate":"2026-11-01T08:00:00Z","status":"completed","duration":1800},
            {"id":"undated","title":"Trailer","status":"new"},
            {"id":"new","title":"Episode 2","publishDate":"2026-12-01T08:00:00Z","status":"downloading"},
            {"id":"skipped","streamId":"so-skipped","title":"Episode 0","publishDate":"2026-10-01T08:00:00Z","status":"skipped"}]}]}""",
        )
        val episodes = client.episodes("ch")
        assertEquals(listOf("new", "old", "skipped", "undated"), episodes.map { it.id })
        val song = episodes.mapNotNull { it.song }.single()
        assertEquals(listOf<Any?>("so-old", "Episode 1", "Tech Talk", "pc", 1800, true), listOf(song.id, song.title, song.album, song.coverArt, song.duration, song.episode))
        // It has a place in the queue of the server, but it is not music to learn from.
        assertFalse(song.live || song.music)
        assertEquals("ch", server.takeRequest().url.queryParameter("id"))
    }

    @Test fun showsHaveANameEvenWithoutATitle() = runBlocking {
        ok(""""podcasts":{"channel":[{"id":"a","title":"Tech Talk","description":"Weekly."},{"id":"b","url":"https://feeds.example.com/b.xml"},{"id":"c"}]}""")
        assertEquals(listOf("Tech Talk", "https://feeds.example.com/b.xml", "c"), client.shows().map { it.title })
        assertEquals("false", server.takeRequest().url.queryParameter("includeEpisodes"))
    }

    @Test fun theNewestEpisodesAreOptional() = runBlocking {
        ok(""""newestPodcasts":{"episode":[{"id":"a","streamId":"so-a","channelId":"ch","title":"Episode 1","status":"completed"}]}""")
        val episode = client.newestEpisodes(5).single()
        assertEquals("so-a", episode.song?.id)
        // Here they come without their show, which the list of shows has.
        val song = episode.from(listOf(Show("other", "Other"), Show("ch", "Tech Talk", coverArt = "pc"))).song
        assertEquals(listOf<String?>("Tech Talk", "Tech Talk", "pc"), listOf(song?.album, song?.subtitle, song?.coverArt))
        assertEquals(episode, episode.from(emptyList()))
        failed()
        assertEquals(emptyList(), client.newestEpisodes(5))
    }

    @Test fun aQueueFromTheDesktopIsFromAnotherApp() = runBlocking {
        fun saved(by: String) = ok(""""playQueue":{"current":"1","changedBy":"$by","entry":[{"id":"1"}]}""")
        saved("loom")
        assertTrue(client.playQueue()!!.fromAnotherApp)
        val own = server.takeRequest().url.queryParameter("c")!!
        saved(own)
        assertFalse(client.playQueue()!!.fromAnotherApp)
        ok(""""playQueue":{"current":"1","entry":[{"id":"1"}]}""")
        assertFalse(client.playQueue()!!.fromAnotherApp)
    }

    @Test fun lyricsPreferSynced() = runBlocking {
        ok(""""lyricsList":{"structuredLyrics":[{"synced":false,"line":[{"value":"a"}]},{"synced":true,"line":[{"start":1000,"value":"one"},{"start":2500,"value":"two"}]}]}""")
        val lyrics = client.lyrics(Song("1"))!!
        assertTrue(lyrics.synced)
        assertEquals(listOf(-1, 0, 0, 1, 1), listOf(0L, 1000L, 2499L, 2500L, 9000L).map(lyrics::lineAt))
    }

    @Test fun lyricsKnowWhenEachWordIsSung() = runBlocking {
        ok(""""lyricsList":{"structuredLyrics":[{"kind":"translation","synced":true,"line":[{"start":0,"value":"no"}]},
            {"kind":"main","synced":true,"line":[{"start":1000,"value":" Qué niña"},{"start":4000,"value":"two"},{"start":5000,"value":"bad"}],
            "cueLine":[{"index":0,"start":1000,"value":" Qué niña","cue":[{"start":1000,"end":1500,"byteStart":1,"byteEnd":4,"value":"Qué"},{"start":2000,"end":3000,"byteStart":6,"byteEnd":10,"value":"niña"}]},
            {"index":2,"start":5000,"value":"bad","cue":[{"start":5000,"byteStart":0,"byteEnd":40,"value":"bad"}]}]}]}""")
        val lyrics = client.lyrics(Song("1"))!!
        assertTrue(lyrics.hasWords)
        val (first, second, third) = lyrics.lines
        assertEquals("Qué niña", first.text)
        assertEquals(listOf("Qué", "niña"), first.words.map { first.text.substring(it.from, it.to) })
        assertEquals(listOf(0f, 0f, 8f), listOf(0.0, 1000.0, 9000.0).map(Sweep(first, FloatArray(first.text.length) { 1f })::at))
        assertTrue(second.words.isEmpty() && third.words.isEmpty())
        assertTrue(server.takeRequest().url.queryParameter("enhanced") == "true")
    }

    @Test fun lyricsFallBackToPlainText() = runBlocking {
        ok(""""lyricsList":{}""")
        ok(""""lyrics":{"value":"[00:01.50]one\n[00:03]two"}""")
        assertEquals(listOf(1500L, 3000L), client.lyrics(Song("1"))!!.lines.map { it.startMs })
    }

    @Test fun coverSupportIsProbed() = runBlocking {
        answer("""{"ok":true}""")
        answer("nope", 404)
        answer("<html></html>")
        assertEquals(listOf(true, false, false), List(3) { client.canChangeCovers() })
    }

    @Test fun aWebPageDoesNotJoinSongs() = runBlocking {
        answer("<html></html>")
        answer("{}")
        assertEquals(listOf(false, true), List(2) { client.canMix() })
    }

    @Test fun joiningSongs() = runBlocking {
        answer("a and b are needed", 400)
        answer("nope", 404)
        assertEquals(listOf(true, false), List(2) { client.canMix() })
        repeat(2) { server.takeRequest() }
        answer("""{"2":"mix","3":"tempo"}""")
        assertEquals(mapOf("2" to SubsonicClient.MIXES, "3" to "tempo"), client.mixes("1", listOf("2", "3")))
        val url = server.takeRequest().url
        assertEquals("/music/hub/api/automix/match", url.encodedPath)
        assertEquals(listOf("1") to listOf("2", "3"), url.queryParameterValues("a") to url.queryParameterValues("b"))
        answer("""{"state":"wait"}""", 202)
        assertNull(client.mix("1", "2"))
        answer("""{"state":"ready","leave":132.028662,"enter":24.1,"drop":24.0,"length":48.0,"glide":1.5,"lead":0.02322,"gainA":0.5,"gainB":0.6}""")
        assertEquals(132.028662, client.mix("1", "2")?.leave)
        answer("""{"state":"no","why":"tempo"}""", 409)
        assertEquals(-409, assertFailsWith<ServerException> { client.mix("1", "2") }.code)
        // An older server that does not say everything is as good as none.
        answer("""{"state":"ready","leave":1,"enter":2,"drop":1,"length":3}""")
        assertFailsWith<ServerException> { client.mix("1", "2") }
        Unit
    }

    @Test fun addresses() {
        fun parse(text: String) = SubsonicClient.parseAddress(text)?.toString()
        assertEquals("http://10.0.0.2:4533/", parse(" 10.0.0.2:4533/ "))
        assertEquals("https://a.example/music/", parse("https://a.example/music/rest"))
        assertNull(parse(" "))
        assertNull(parse("http://"))
    }
}
