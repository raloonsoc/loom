package loom.core

import java.io.File
import java.io.IOException
import java.io.InterruptedIOException
import java.net.ConnectException
import java.security.MessageDigest
import java.time.Instant
import java.util.concurrent.TimeUnit
import kotlin.random.Random
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.runInterruptible
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import okhttp3.FormBody
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody

/** The server answered, but said no. */
class ServerException(val code: Int, message: String) : IOException(message) {
    val badLogin get() = code in 40..44
}

class SubsonicClient(
    http: OkHttpClient,
    private val base: HttpUrl,
    private val user: String,
    private val password: () -> String,
) {
    private val http = http.newBuilder().readTimeout(30, TimeUnit.SECONDS).build()

    /** Joining two songs or changing a cover can take the server a while. */
    private val patient = http.newBuilder().readTimeout(3, TimeUnit.MINUTES).build()

    private val auth: List<Pair<String, String>> by lazy {
        val salt = Random.nextBytes(8).toHex()
        val token = MessageDigest.getInstance("MD5").digest((password() + salt).toByteArray()).toHex()
        listOf("u" to user, "t" to token, "s" to salt, "v" to VERSION, "c" to CLIENT)
    }

    fun url(endpoint: String, vararg params: Pair<String, Any?>): HttpUrl =
        base.newBuilder().addPathSegments("rest/$endpoint").apply {
            auth.forEach { (k, v) -> addQueryParameter(k, v) }
            params.forEach { (k, v) -> if (v != null) addQueryParameter(k, v.toString()) }
        }.build()

    fun streamUrl(id: String, maxBitRate: Int): String = url("stream", "id" to id, "maxBitRate" to maxBitRate.takeIf { it > 0 }).toString()

    /** The server converts the song to MP3 while it is heard. Its bytes say where each second is, so the player can jump within it. */
    fun convertedUrl(id: String, kbps: Int): String = url("stream", "id" to id, "format" to "mp3", "maxBitRate" to kbps).toString()

    fun downloadUrl(id: String): String = url("download", "id" to id).toString()

    fun coverUrl(id: String, size: Int): String = url("getCoverArt", "id" to id, "size" to size).toString()

    suspend fun ping() {
        call("ping")
    }

    suspend fun playlists(): List<Playlist> = call("getPlaylists").at<Playlists>("playlists")?.playlist.orEmpty()

    suspend fun playlist(id: String): Playlist = call("getPlaylist", "id" to id).need<Playlist>("playlist")
        .let { list -> list.copy(entry = list.entry.inLibrary()) }

    suspend fun createPlaylist(name: String, songs: List<String>): Playlist? =
        call("createPlaylist", listOf("name" to name) + songs.map { "songId" to it }).at("playlist")

    suspend fun renamePlaylist(id: String, name: String) {
        call("updatePlaylist", "playlistId" to id, "name" to name)
    }

    suspend fun addToPlaylist(id: String, songs: List<String>) = songs.chunked(200).forEach { some ->
        call("updatePlaylist", listOf("playlistId" to id) + some.map { "songIdToAdd" to it })
    }

    /** [index] is where [song] was seen in [playlist]; the list is read again in case it moved. */
    suspend fun removeFromPlaylist(id: String, song: String, index: Int) {
        // The server counts every song, also the ones that are not shown.
        val shown = call("getPlaylist", "id" to id).need<Playlist>("playlist").entry.withIndex().filter { inLibrary(it.value.id) }
        val at = shown.getOrNull(index)?.takeIf { it.value.id == song } ?: shown.find { it.value.id == song } ?: return
        call("updatePlaylist", "playlistId" to id, "songIndexToRemove" to "${at.index}")
    }

    /** Moves the song at [index] to [place] in a playlist whose songs were [seen] in that order. */
    suspend fun moveInPlaylist(id: String, seen: List<String>, index: Int, place: Int) {
        val all = call("getPlaylist", "id" to id).need<Playlist>("playlist").entry.mapTo(ArrayList()) { it.id }
        val shown = all.indices.filter { inLibrary(all[it]) }
        // The whole list is sent, so what another device did in the meantime would be lost.
        if (shown.map { all[it] } != seen || index !in seen.indices || place !in seen.indices) throw ServerException(0, "The playlist has changed on the server")
        shown.zip(seen.moved(index, place)) { at, song -> all[at] = song }
        call("createPlaylist", listOf("playlistId" to id) + all.map { "songId" to it })
    }

    suspend fun deletePlaylist(id: String) {
        call("deletePlaylist", "id" to id)
    }

    /** The albums from [offset] on. What is left out here still counts for the server. */
    suspend fun albumPage(source: AlbumSource, size: Int, offset: Int = 0): AlbumPage {
        val page = call("getAlbumList2", *source.params.toTypedArray(), "size" to "$size", "offset" to "$offset").at<Albums>("albumList2")?.album.orEmpty()
        return AlbumPage(page.filter { inLibrary(it.id) }, (offset + page.size).takeIf { page.size >= size })
    }

    suspend fun album(id: String): Album = call("getAlbum", "id" to id).need<Album>("album").inLibrary()

    suspend fun genres(): List<Genre> = call("getGenres").at<Genres>("genres")?.genre.orEmpty().filter { it.value.isNotBlank() }

    /** The folders everything else is in. */
    suspend fun folderIndex(): FolderContents {
        val root = call("getIndexes").at<Indexes>("indexes") ?: return FolderContents()
        val rest = contents(root.child)
        return rest.copy(folders = root.index.flatMap { it.artist } + rest.folders)
    }

    suspend fun folder(id: String): FolderContents = contents(call("getMusicDirectory", "id" to id).need<Directory>("directory").child)

    /** Not every server has the [LibrarySection.optional] ones. */
    suspend fun has(section: LibrarySection): Boolean = try {
        when (section) {
            LibrarySection.Folders -> folderIndex()
            LibrarySection.Radio -> stations()
            LibrarySection.Podcasts -> shows()
            else -> Unit
        }
        true
    } catch (_: ServerException) {
        false
    }

    suspend fun stations(): List<Song> = call("getInternetRadioStations").at<Radio>("internetRadioStations")?.internetRadioStation.orEmpty().mapNotNull { station ->
        val stream = station.streamUrl.trim().takeIf { it.toHttpUrlOrNull() != null }
        stream?.let { Song("station:${station.id}", station.name, stream = it) }
    }

    suspend fun shows(): List<Show> = channels("includeEpisodes" to "false").map { it.show() }

    /** The newest first. */
    suspend fun episodes(show: String): List<Episode> = channels("id" to show, "includeEpisodes" to "true")
        .flatMap { channel -> channel.episode.map { it.episode(channel).from(listOf(channel.show())) } }.sortedWith(compareByDescending(nullsFirst<Instant>()) { instant(it.published) })

    /** Not every server that has podcasts knows this. */
    suspend fun newestEpisodes(count: Int): List<Episode> = try {
        call("getNewestPodcasts", "count" to "$count").at<Channel>("newestPodcasts")?.episode.orEmpty().map { it.episode() }
    } catch (_: ServerException) {
        emptyList()
    }

    private suspend fun channels(vararg params: Pair<String, String>) = call("getPodcasts", *params).at<Podcasts>("podcasts")?.channel.orEmpty()

    private fun contents(children: List<JsonObject>): FolderContents {
        fun JsonObject.says(key: String) = (get(key) as? JsonPrimitive)?.booleanOrNull == true
        val (folders, files) = children.partition { it.says("isDir") }
        return FolderContents(
            folders.map { child -> decode<Song>(child).let { Folder(it.id, it.title) } },
            files.filterNot { it.says("isVideo") }.map { decode<Song>(it) }.inLibrary(),
        )
    }

    suspend fun artists(): List<Artist> =
        call("getArtists").at<Artists>("artists")?.index.orEmpty().flatMap { it.artist }.filter { inLibrary(it.id) }

    suspend fun artist(id: String): Artist = call("getArtist", "id" to id).need<Artist>("artist").inLibrary()

    /** Not every server knows this, so failing to answer is the same as having none. */
    suspend fun topSongs(artist: String, count: Int): List<Song> = try {
        call("getTopSongs", "artist" to artist, "count" to "$count").at<TopSongs>("topSongs")?.song.orEmpty().inLibrary()
    } catch (_: ServerException) {
        emptyList()
    }

    /** Not every server knows this either. */
    suspend fun artistInfo(id: String): ArtistInfo = try {
        val info = call("getArtistInfo2", "id" to id).at<Info>("artistInfo2") ?: Info()
        // Some servers also name artists they do not have, without an id or with an empty one.
        val similar = info.similarArtist.filter { (it["id"] as? JsonPrimitive)?.contentOrNull?.isNotEmpty() == true }.map { decode<Artist>(it) }
        ArtistInfo(plainText(info.biography).ifEmpty { null }, similar.filter { inLibrary(it.id) })
    } catch (_: ServerException) {
        ArtistInfo()
    }

    /** Songs of the artist and of others like them. Not every server knows this either. */
    suspend fun mixOfArtist(id: String, count: Int): List<Song> = try {
        call("getSimilarSongs2", "id" to id, "count" to "$count").at<TopSongs>("similarSongs2")?.song.orEmpty().inLibrary()
    } catch (_: ServerException) {
        emptyList()
    }

    suspend fun starred(): SearchResult = call("getStarred2").at<SearchResult>("starred2").orEmpty().inLibrary()

    suspend fun search(query: String): SearchResult =
        call("search3", "query" to query, "artistCount" to "6", "albumCount" to "10", "songCount" to "40")
            .at<SearchResult>("searchResult3").orEmpty().inLibrary()

    /** The whole library, a [page] at a time: an empty search finds everything. */
    suspend fun allSongs(most: Int, page: Int = 500): List<Song> = buildList {
        // The server also counts what is left out here.
        while (size < most) {
            val some = call("search3", "query" to "", "artistCount" to "0", "albumCount" to "0", "songCount" to "$page", "songOffset" to "$size")
                .at<SearchResult>("searchResult3").orEmpty().song
            addAll(some)
            if (some.size < page) break
        }
    }.inLibrary()

    suspend fun setStarred(id: String, kind: StarKind, on: Boolean) {
        call(if (on) "star" else "unstar", kind.param to id)
    }

    suspend fun scrobble(song: Song, timeMs: Long, submission: Boolean) {
        if (song.live) return
        call("scrobble", "id" to song.id, "time" to "$timeMs", "submission" to "$submission")
    }

    suspend fun playQueue(): ServerQueue? =
        call("getPlayQueue").at<ServerQueue>("playQueue")?.inLibrary()?.takeIf { it.entry.isNotEmpty() }

    suspend fun savePlayQueue(queue: PlayQueue, positionMs: Long) {
        val current = queue.current?.song?.takeUnless { it.live } ?: return
        val songs = queue.items.map { it.song }.filterNot { it.live }
        call("savePlayQueue", listOf("current" to current.id, "position" to "$positionMs") + songs.map { "id" to it.id })
    }

    suspend fun lyrics(song: Song): Lyrics? {
        val structured = try {
            call("getLyricsBySongId", "id" to song.id, "enhanced" to "true").at<LyricsList>("lyricsList")?.structuredLyrics.orEmpty()
                .filter { it.kind == null || it.kind == "main" }
        } catch (_: ServerException) {
            emptyList()
        }
        val best = structured.firstOrNull { it.synced } ?: structured.firstOrNull()
        if (best != null) {
            val cues = best.cueLine.groupBy { it.index }
            val lines = best.line.mapIndexed { i, line ->
                LyricLine(line.value.trim(), (line.start ?: 0) - best.offset, cues[i]?.first()?.words(line.value, best.offset).orEmpty())
            }
            return if (best.synced) Lyrics(lines.sortedBy { it.startMs }, true)
            else Lyrics(lines.map { it.copy(startMs = null) })
        }
        val plain = call("getLyrics", "artist" to song.artist.orEmpty(), "title" to song.title)
            .at<PlainLyrics>("lyrics")?.value
        return plain?.takeIf { it.isNotBlank() }?.let(Lyrics::parse)
    }

    /** Some servers let clients replace a playlist's cover. Not part of Subsonic. */
    suspend fun canChangeCovers(): Boolean = try {
        execute(Request.Builder().url(base.newBuilder().addPathSegments("hub/api/health").build()).build(), http)
            .let { LoomJson.parseToJsonElement(it).jsonObject["ok"] == JsonPrimitive(true) }
    } catch (error: IOException) {
        if (error is ServerException) false else throw error
    } catch (_: IllegalArgumentException) {
        false
    }

    suspend fun setPlaylistCover(id: String, image: ByteArray?) {
        val url = base.newBuilder().addPathSegments("hub/api/sonora/playlists").addPathSegment(id)
            .addPathSegment("cover").build()
        val request = Request.Builder().url(url)
        if (image == null) request.delete() else request.post(
            MultipartBody.Builder().setType(MultipartBody.FORM)
                .addFormDataPart("file", "cover", image.toRequestBody("application/octet-stream".toMediaType()))
                .build(),
        )
        execute(request.build(), patient)
    }

    /** Some servers keep a copy of the listening history. Not part of Subsonic: null when this one does not. */
    suspend fun savedPlays(after: Long): PlayPage? = plays(Request.Builder().url(playsUrl("$after")))

    suspend fun savePlays(plays: List<PlayRecord>): PlayPage? =
        plays(Request.Builder().url(playsUrl(null)).post(LoomJson.encodeToString(PlayPage(plays = plays)).toRequestBody("application/json".toMediaType())))

    private fun playsUrl(after: String?) = base.newBuilder().addPathSegments("hub/api/history").apply {
        auth.forEach { (k, v) -> addQueryParameter(k, v) }
        if (after != null) addQueryParameter("after", after)
    }.build()

    private suspend fun plays(request: Request.Builder): PlayPage? = try {
        LoomJson.decodeFromString<PlayPage>(execute(request.build(), http)).takeIf { it.ok }
    } catch (_: ServerException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    /** Some servers can join two songs like a DJ. Not part of Subsonic. */
    suspend fun canMix(): Boolean = try {
        LoomJson.decodeFromString<Map<String, String>>(execute(mixRequest("match"), http))
        true
    } catch (error: ServerException) {
        // It complains about the missing songs only if it knows what this is.
        error.code == -400
    } catch (_: IllegalArgumentException) {
        // Others may show their web page instead of saying no.
        false
    }

    /** What the server thinks of playing each of [next] after [song]: [MIXES] when they fit. */
    suspend fun mixes(song: String, next: List<String>): Map<String, String> = try {
        LoomJson.decodeFromString(execute(mixRequest("match", song, next), http))
    } catch (error: IllegalArgumentException) {
        throw ServerException(0, "The server sent an unexpected answer: ${error.message}")
    }

    /** How to join two songs. Null while the server is still preparing it; it says no with an error. */
    suspend fun mix(song: String, next: String): Join? {
        val answer = execute(mixRequest("join", song, listOf(next)), patient)
        return try {
            if (LoomJson.parseToJsonElement(answer).jsonObject["state"] == JsonPrimitive("ready")) LoomJson.decodeFromString<Join>(answer) else null
        } catch (error: IllegalArgumentException) {
            throw ServerException(0, "The server sent an unexpected answer: ${error.message}")
        }
    }

    suspend fun mixAudio(song: String, next: String, to: File) = runInterruptible(Dispatchers.IO) {
        http.newCall(mixRequest("audio", song, listOf(next))).execute().use { response ->
            if (!response.isSuccessful) throw ServerException(-response.code, "The server answered ${response.code}")
            to.outputStream().use { response.body.byteStream().copyTo(it) }
        }
    }

    private fun mixRequest(what: String, song: String? = null, next: List<String> = emptyList()) = Request.Builder().url(
        base.newBuilder().addPathSegments("hub/api/automix/$what").apply {
            auth.forEach { (k, v) -> addQueryParameter(k, v) }
            if (song != null) addQueryParameter("a", song)
            next.forEach { addQueryParameter("b", it) }
        }.build(),
    ).build()

    private suspend fun call(endpoint: String, vararg params: Pair<String, String>) =
        call(endpoint, params.toList(), http)

    private suspend fun call(
        endpoint: String,
        params: List<Pair<String, String>>,
        client: OkHttpClient = http,
    ): JsonObject {
        val all = auth + ("f" to "json") + params
        val url = base.newBuilder().addPathSegments("rest/$endpoint")
        // Long lists of ids do not fit in an address.
        val request = if (params.size > 40) {
            val form = FormBody.Builder().apply { all.forEach { (k, v) -> add(k, v) } }.build()
            Request.Builder().url(url.build()).post(form).build()
        } else {
            all.forEach { (k, v) -> url.addQueryParameter(k, v) }
            Request.Builder().url(url.build()).build()
        }
        val body = execute(request, client)
        return parse(body)
    }

    private fun parse(body: String): JsonObject {
        val response = try {
            LoomJson.parseToJsonElement(body).jsonObject["subsonic-response"]?.jsonObject
        } catch (_: IllegalArgumentException) {
            null
        } ?: throw ServerException(-1, "This address is not a Subsonic server")
        if ((response["status"] as? JsonPrimitive)?.contentOrNull != "ok") {
            val error = response["error"] as? JsonObject
            throw ServerException(
                (error?.get("code") as? JsonPrimitive)?.intOrNull ?: 0,
                (error?.get("message") as? JsonPrimitive)?.contentOrNull ?: "The server rejected the request",
            )
        }
        return response
    }

    private suspend fun execute(request: Request, client: OkHttpClient): String = try {
        runInterruptible(Dispatchers.IO) { fetch(request, client) }
    } catch (error: IOException) {
        // Giving up on a request looks like a broken connection; nobody is waiting for that answer.
        currentCoroutineContext().ensureActive()
        throw error
    }

    private fun fetch(request: Request, client: OkHttpClient): String {
        fun once() = client.newCall(request).execute().use { response ->
            if (!response.isSuccessful) throw ServerException(-response.code, "The server answered ${response.code}")
            response.body.string()
        }
        return try {
            once()
        } catch (error: IOException) {
            // A phone changes networks often and leaves dead connections behind; a new one usually works.
            val broken = error !is ServerException && error !is InterruptedIOException && error !is ConnectException
            if (request.method == "GET" && broken) once() else throw error
        }
    }

    private inline fun <reified T> JsonObject.at(key: String): T? =
        (get(key) as? JsonObject)?.let { decode<T>(it) }

    private inline fun <reified T> JsonObject.need(key: String): T =
        at<T>(key) ?: throw ServerException(0, "The server sent an incomplete answer")

    private inline fun <reified T> decode(element: JsonElement): T = try {
        LoomJson.decodeFromJsonElement<T>(element)
    } catch (error: IllegalArgumentException) {
        throw ServerException(0, "The server sent an unexpected answer: ${error.message}")
    }

    enum class StarKind(val param: String) { Song("id"), Album("albumId"), Artist("artistId") }

    companion object {
        /** Not `loom`: that is the desktop app, and its queue would pass for this one's. */
        const val CLIENT = "loom-android"
        const val MIXES = "mix"
        private const val VERSION = "1.16.1"

        /** Accepts what people type: no scheme, a trailing slash, or the /rest path. */
        fun parseAddress(text: String): HttpUrl? {
            val trimmed = text.trim().trimEnd('/').removeSuffix("/rest")
            if (trimmed.isEmpty() || trimmed.endsWith(":")) return null
            val url = if ("://" in trimmed) trimmed else "http://$trimmed"
            return "$url/".toHttpUrlOrNull()
        }

        private fun ByteArray.toHex() = joinToString("") { "%02x".format(it) }

        private fun SearchResult?.orEmpty() = this ?: SearchResult()
    }

    @Serializable private class Playlists(val playlist: List<Playlist> = emptyList())
    @Serializable private class Albums(val album: List<Album> = emptyList())
    @Serializable private class Info(val biography: String = "", val similarArtist: List<JsonObject> = emptyList())
    @Serializable private class Genres(val genre: List<Genre> = emptyList())
    @Serializable private class Indexes(val index: List<Letter> = emptyList(), val child: List<JsonObject> = emptyList())
    @Serializable private class Letter(val artist: List<Folder> = emptyList())
    @Serializable private class Directory(val child: List<JsonObject> = emptyList())
    @Serializable private class Radio(val internetRadioStation: List<Station> = emptyList())
    @Serializable private class Station(val id: String, val name: String = "", val streamUrl: String = "")
    @Serializable private class Podcasts(val channel: List<Channel> = emptyList())
    @Serializable private class Channel(
        val id: String = "", val title: String? = null, val url: String? = null, val description: String? = null, val coverArt: String? = null,
        val episode: List<Item> = emptyList(),
    ) {
        fun show() = Show(id, title ?: url ?: id, description, coverArt)
    }
    /** An episode has its own id, and another one for its audio. */
    @Serializable private class Item(
        val id: String, val streamId: String? = null, val title: String = "", val publishDate: String? = null, val status: String? = null,
        val duration: Int = 0, val coverArt: String? = null, val album: String? = null, val artist: String? = null, val channelId: String? = null,
    ) {
        fun episode(show: Channel? = null) = Episode(
            id, title, publishDate, duration,
            streamId?.takeIf { status == "completed" }?.let { Song(it, title, artist, album, coverArt = coverArt, duration = duration, episode = true) },
            channelId ?: show?.id,
        )
    }
    @Serializable private class Artists(val index: List<Index> = emptyList())
    @Serializable private class Index(val artist: List<Artist> = emptyList())
    @Serializable private class TopSongs(val song: List<Song> = emptyList())
    @Serializable private class LyricsList(val structuredLyrics: List<Structured> = emptyList())
    @Serializable private class Structured(
        val synced: Boolean = false,
        val offset: Long = 0,
        val line: List<Line> = emptyList(),
        val kind: String? = null,
        val cueLine: List<CueLine> = emptyList(),
    )
    @Serializable private class CueLine(val index: Int = -1, val value: String = "", val cue: List<Cue> = emptyList()) {
        /** The times of each word, or nothing when they do not belong to [line] or go backwards. */
        fun words(line: String, offset: Long): List<LyricWord> {
            if (value.trim() != line.trim()) return emptyList()
            val margin = value.length - value.trimStart().length
            val words = cue.map {
                val word = Lyrics.word(value, it.byteStart, it.byteEnd, it.start - offset, it.end?.minus(offset)) ?: return emptyList()
                word.copy(from = word.from - margin, to = word.to - margin)
            }
            val ordered = words.zipWithNext().all { (a, b) -> a.startMs <= b.startMs && a.to <= b.from }
            return if (ordered && words.all { it.from >= 0 && it.to <= value.trim().length }) words else emptyList()
        }
    }
    @Serializable private class Cue(val start: Long = 0, val end: Long? = null, val byteStart: Int = -1, val byteEnd: Int = -1)
    @Serializable private class Line(val value: String = "", val start: Long? = null)
    @Serializable private class PlainLyrics(val value: String? = null)
}
