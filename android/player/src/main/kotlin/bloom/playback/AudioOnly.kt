package bloom.playback

import androidx.annotation.OptIn
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec

/** Subsonic reports errors as a normal text answer; without this they would be cached as audio. */
@OptIn(UnstableApi::class)
class AudioOnly private constructor(private val inner: DataSource) : DataSource by inner {
    override fun open(dataSpec: DataSpec): Long {
        val length = inner.open(dataSpec)
        val type = inner.responseHeaders.entries.firstOrNull { it.key.equals("Content-Type", true) }?.value?.firstOrNull().orEmpty()
        if ("json" in type || "xml" in type || "html" in type) {
            val answer = ByteArray(1000)
            val read = inner.read(answer, 0, answer.size).coerceAtLeast(0)
            inner.close()
            throw DataSourceException("The server sent no audio: ${String(answer, 0, read)}", null, PlaybackException.ERROR_CODE_IO_FILE_NOT_FOUND)
        }
        return length
    }

    override fun getResponseHeaders(): Map<String, List<String>> = inner.responseHeaders

    class Factory(private val inner: DataSource.Factory) : DataSource.Factory {
        override fun createDataSource() = AudioOnly(inner.createDataSource())
    }
}
