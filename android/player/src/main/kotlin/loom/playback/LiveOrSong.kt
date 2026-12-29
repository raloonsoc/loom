package loom.playback

import androidx.annotation.OptIn
import androidx.core.net.toUri
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import java.io.ByteArrayOutputStream
import loom.core.Stations

/** Songs are kept as they are heard. A station never ends, so nothing of it is; its address may be that of a list. */
@OptIn(UnstableApi::class)
class LiveOrSong private constructor(private val songs: DataSource, private val live: DataSource) : DataSource {
    private var now = songs

    override fun open(dataSpec: DataSpec): Long {
        now = if (dataSpec.key == LIVE) live else songs
        if (now === songs) return songs.open(dataSpec)
        val spec = dataSpec.buildUpon().setKey(null).setPosition(0).setLength(C.LENGTH_UNSET.toLong()).build()
        return live.open(if (Stations.isList("${spec.uri}")) spec.withUri(streamIn(spec)) else spec)
    }

    private fun streamIn(spec: DataSpec) = try {
        live.open(spec.buildUpon().setHttpRequestHeaders(emptyMap()).build())
        val list = ByteArrayOutputStream()
        val some = ByteArray(4096)
        while (list.size() < LONGEST_LIST) {
            val read = live.read(some, 0, some.size)
            if (read == C.RESULT_END_OF_INPUT) break
            list.write(some, 0, read)
        }
        Stations.firstStream(list.toString("UTF-8"))?.toUri()
    } finally {
        live.close()
    } ?: throw DataSourceException("The list of the station has no stream", null, PlaybackException.ERROR_CODE_PARSING_MANIFEST_MALFORMED)

    override fun read(buffer: ByteArray, offset: Int, length: Int) = now.read(buffer, offset, length)
    override fun getUri() = now.uri
    override fun getResponseHeaders(): Map<String, List<String>> = now.responseHeaders
    override fun close() = now.close()

    override fun addTransferListener(transferListener: TransferListener) {
        songs.addTransferListener(transferListener)
        live.addTransferListener(transferListener)
    }

    class Factory(private val songs: DataSource.Factory, private val live: DataSource.Factory) : DataSource.Factory {
        override fun createDataSource() = LiveOrSong(songs.createDataSource(), live.createDataSource())
    }

    companion object {
        /** Marks, as the key of what is asked for, that it is a station. */
        const val LIVE = "live"
        private const val LONGEST_LIST = 64 * 1024
    }
}
