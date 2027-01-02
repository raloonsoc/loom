package loom.playback

import android.net.Uri
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MimeTypes
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.FileDataSource
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.CacheWriter
import androidx.media3.datasource.cache.ContentMetadata
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.mediacodec.MediaCodecUtil
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runInterruptible
import kotlinx.coroutines.withContext
import loom.Engine
import loom.core.Song
import loom.core.conversion
import loom.core.dolby
import loom.data.Link

/** Where a song's audio comes from: a downloaded file, the cache, or the server. */
@OptIn(UnstableApi::class)
class AudioStore(private val graph: Engine, private val route: (DataSource.Factory) -> DataSource.Factory = { it }) {
    private val folder = graph.app.filesDir.resolve("stream")
    private val cache by lazy {
        SimpleCache(
            folder,
            LeastRecentlyUsedCacheEvictor(graph.settings.cacheMb.value * 1024L * 1024L),
            StandaloneDatabaseProvider(graph.app),
        )
    }
    // A song starts at once; silence means trouble.
    private val http by lazy { graph.http.newBuilder().readTimeout(12, TimeUnit.SECONDS).build() }

    val source: CacheDataSource.Factory by lazy {
        CacheDataSource.Factory().setCache(cache)
            .setUpstreamDataSourceFactory(DefaultDataSource.Factory(graph.app, route(AudioOnly.Factory(OkHttpDataSource.Factory(http)))))
            .setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR or CacheDataSource.FLAG_BLOCK_ON_CACHE)
    }

    /** What the player reads from. */
    val player: DataSource.Factory by lazy { LiveOrSong.Factory(source, AudioOnly.Factory(OkHttpDataSource.Factory(http))) }

    private fun bitRate() =
        if (graph.network.link.value == Link.Metered) graph.settings.mobileBitRate.value else graph.settings.wifiBitRate.value

    /** Songs that this device can only play once the server converts them. */
    private val undecodable = ConcurrentHashMap.newKeySet<String>()

    /** Songs above the limit that the server could not convert. */
    private val unconvertible = ConcurrentHashMap.newKeySet<String>()

    private val decodesDolby by lazy {
        try {
            MediaCodecUtil.getDecoderInfos(MimeTypes.AUDIO_E_AC3, false, false).isNotEmpty()
        } catch (_: MediaCodecUtil.DecoderQueryException) {
            false
        }
    }

    private fun needsConversion(song: Song) = song.id in undecodable || song.dolby && !decodesDolby

    /** From now on the server converts [song], which cannot be played as it is. False if it already did. */
    fun convert(song: Song) = !song.live && !needsConversion(song) && undecodable.add(song.id)

    /** From now on [song] is asked for as it is, whatever the limit. False if it already was, or cannot be played like that. */
    fun leave(song: Song) = !needsConversion(song) && unconvertible.add(song.id)

    /** [kbps] is what the server converts it to, or 0 for the file as it is. */
    private fun key(song: Song, kbps: Int) = "${graph.accounts.current.value?.key}/${song.id}/${if (kbps > 0) "$CONVERTED$kbps" else ORIGINAL}"

    private fun limitedKey(song: Song, limit: Int) = key(song, if (song.id in unconvertible) 0 else song.conversion(limit))

    private fun length(key: String) = ContentMetadata.getContentLength(cache.getContentMetadata(key))

    private fun cached(key: String): Boolean {
        val length = length(key)
        return length > 0 && cache.isCached(key, 0, length)
    }

    /** Prefers a copy already on the phone, whatever its quality. */
    private fun bestKey(song: Song): String {
        val limit = bitRate()
        if (needsConversion(song)) return key(song, if (limit > 0) minOf(limit, CONVERTED_KBPS) else CONVERTED_KBPS)
        val wanted = limitedKey(song, limit)
        if (cached(wanted)) return wanted
        return listOf(0, graph.settings.wifiBitRate.value, graph.settings.mobileBitRate.value)
            .map { limitedKey(song, it) }.firstOrNull(::cached) ?: wanted
    }

    /** The downloaded file, if it can be played. */
    private fun file(song: Song) = if (needsConversion(song)) null else graph.downloads.fileOf(song.id)

    fun onPhone(song: Song) = file(song) != null || cached(bestKey(song))

    fun item(song: Song, uid: Long): MediaItem {
        // With a type, nobody guesses another one from an address that ends like a list.
        song.stream?.let { return MediaItem.Builder().setMediaId("$uid").setUri(it).setMimeType(MimeTypes.AUDIO_MPEG).setCustomCacheKey(LiveOrSong.LIVE).build() }
        val file = file(song)?.takeIf { it.exists() }
        val builder = MediaItem.Builder().setMediaId("$uid")
        if (file != null) return builder.setUri(Uri.fromFile(file)).build()
        val key = bestKey(song)
        return builder.setUri(url(song, key)).setCustomCacheKey(key).build()
    }

    /** Whether [item] is the file as the server keeps it, and not a copy made lighter for this phone. */
    fun original(item: MediaItem): Boolean {
        val from = item.localConfiguration ?: return false
        return from.uri.scheme == "file" || from.customCacheKey?.endsWith("/$ORIGINAL") == true
    }

    private fun url(song: Song, key: String): String {
        val account = graph.accounts.current.value ?: return "http://localhost/"
        val quality = key.substringAfterLast('/')
        val client = graph.accounts.client(account)
        return if (quality == ORIGINAL) client.streamUrl(song.id) else client.convertedUrl(song.id, quality.removePrefix(CONVERTED).toInt())
    }

    /**
     * For the watch: the song converted to [kbps], or a copy already here if it is about as light. With 0, which is what the watch
     * asks when the file is light enough, it is the file as it is. Returns its bytes from [from] on.
     */
    fun open(song: Song, kbps: Int, from: Long): Pair<DataSource, Long> {
        val most = if (kbps > 0) song.duration * kbps * 1000L / 8 * 3 / 2 else Long.MAX_VALUE
        // If the watch wants it converted, it may be because it does not play Dolby.
        val foreign = song.dolby && kbps > 0
        val file = if (foreign) null else graph.downloads.fileOf(song.id)?.takeIf { it.exists() && it.length() < most }
        val key = if (foreign) key(song, kbps) else bestKey(song).takeIf { cached(it) && length(it) < most } ?: key(song, kbps)
        val spec = DataSpec.Builder().setPosition(from)
            .apply { if (file != null) setUri(Uri.fromFile(file)) else setUri(url(song, key)).setKey(key) }.build()
        val source = if (file != null) FileDataSource() else source.createDataSource()
        return source to source.open(spec)
    }

    suspend fun preload(song: Song) {
        if (song.live || onPhone(song)) return
        val key = bestKey(song)
        val spec = DataSpec.Builder().setUri(url(song, key)).setKey(key).build()
        val writer = CacheWriter(source.createDataSourceForDownloading(), spec, null, null)
        withContext(Dispatchers.IO) {
            try {
                runInterruptible { writer.cache() }
            } catch (_: IOException) {
                // Only a head start; the player asks again when it needs the song.
            }
        }
    }

    /** What was kept of [song] cannot be played: the next time it is asked for again. */
    suspend fun forget(song: Song) = withContext(Dispatchers.IO) { if (!song.live) cache.removeResource(bestKey(song)) }

    suspend fun cacheBytes(): Long = withContext(Dispatchers.IO) { cache.cacheSpace }

    suspend fun clearCache() = withContext(Dispatchers.IO) {
        cache.keys.toList().forEach(cache::removeResource)
    }

    companion object {
        private const val ORIGINAL = "0"
        private const val CONVERTED = "mp3-"
        private const val CONVERTED_KBPS = 256

        /** Whether it is a copy that the server makes while it is heard. */
        fun converted(item: MediaItem) = item.localConfiguration?.customCacheKey?.substringAfterLast('/')?.startsWith(CONVERTED) == true
    }
}
