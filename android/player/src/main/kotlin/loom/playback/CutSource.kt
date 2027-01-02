package loom.playback

import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Timeline
import androidx.media3.common.util.UnstableApi
import androidx.media3.decoder.DecoderInputBuffer
import androidx.media3.exoplayer.FormatHolder
import androidx.media3.exoplayer.source.ClippingMediaPeriod
import androidx.media3.exoplayer.source.ForwardingTimeline
import androidx.media3.exoplayer.source.MediaPeriod
import androidx.media3.exoplayer.source.MediaSource
import androidx.media3.exoplayer.source.SampleStream
import androidx.media3.exoplayer.source.WrappingMediaSource
import androidx.media3.exoplayer.trackselection.ExoTrackSelection
import androidx.media3.exoplayer.upstream.Allocator
import kotlin.math.roundToInt

/**
 * A song whose end can be brought forward, and put back, while it plays: replace its item with one that is clipped.
 * Clipping the start only says where it begins when its turn comes; the times are still those of the whole song.
 */
@OptIn(UnstableApi::class)
class CutSource(song: MediaSource, @Volatile private var item: MediaItem) : WrappingMediaSource(song) {
    private var whole: Timeline? = null
    private val periods = mutableListOf<ClippingMediaPeriod>()
    private val end get() = item.clippingConfiguration.endPositionUs

    override fun getMediaItem() = item

    override fun canUpdateMediaItem(mediaItem: MediaItem) = mediaItem.localConfiguration?.uri == item.localConfiguration?.uri

    override fun updateMediaItem(mediaItem: MediaItem) {
        item = mediaItem
        periods.forEach { it.updateClipping(0, end) }
        whole?.let { refreshSourceInfo(Cut(it, item)) }
    }

    override fun onChildSourceInfoRefreshed(newTimeline: Timeline) {
        whole = newTimeline
        refreshSourceInfo(Cut(newTimeline, item))
    }

    override fun createPeriod(id: MediaSource.MediaPeriodId, allocator: Allocator, startPositionUs: Long): MediaPeriod =
        super.createPeriod(id, allocator, startPositionUs).let { song ->
            val lead = item.localConfiguration?.tag as? Long
            ClippingMediaPeriod(if (lead != null) Led(song, lead) else song, false, 0, end).also(periods::add)
        }

    override fun releasePeriod(mediaPeriod: MediaPeriod) {
        periods.remove(mediaPeriod)
        val song = (mediaPeriod as ClippingMediaPeriod).mediaPeriod
        super.releasePeriod((song as? Led)?.song ?: song)
    }

    /** Decodes the first [lead] microseconds but keeps them silent, as if they were the padding some files start with. */
    private class Led(val song: MediaPeriod, private val lead: Long) : MediaPeriod by song {
        override fun selectTracks(
            selections: Array<out ExoTrackSelection?>, mayRetainStreamFlags: BooleanArray,
            streams: Array<SampleStream?>, streamResetFlags: BooleanArray, positionUs: Long,
        ): Long {
            val inner = Array(streams.size) { (streams[it] as? Stream)?.song }
            val at = song.selectTracks(selections, mayRetainStreamFlags, inner, streamResetFlags, positionUs)
            for (i in streams.indices) {
                val old = streams[i] as? Stream
                streams[i] = inner[i]?.let { if (old?.song === it) old else Stream(it) }
            }
            return at
        }

        inner class Stream(val song: SampleStream) : SampleStream by song {
            override fun readData(holder: FormatHolder, buffer: DecoderInputBuffer, readFlags: Int): Int {
                val result = song.readData(holder, buffer, readFlags)
                val format = holder.format
                if (result == C.RESULT_FORMAT_READ && format != null) {
                    holder.format = format.buildUpon().setEncoderDelay((lead * format.sampleRate / 1_000_000.0).roundToInt()).build()
                }
                return result
            }
        }
    }

    private class Cut(whole: Timeline, private val item: MediaItem) : ForwardingTimeline(whole) {
        private val end = item.clippingConfiguration.endPositionMs

        override fun getWindow(windowIndex: Int, window: Window, defaultPositionProjectionUs: Long): Window {
            super.getWindow(windowIndex, window, defaultPositionProjectionUs)
            window.mediaItem = item
            window.defaultPositionUs = item.clippingConfiguration.startPositionUs
            if (end >= 0) window.durationUs = item.clippingConfiguration.endPositionUs
            return window
        }

        override fun getPeriod(periodIndex: Int, period: Period, setIds: Boolean): Period {
            super.getPeriod(periodIndex, period, setIds)
            if (end >= 0) period.durationUs = item.clippingConfiguration.endPositionUs
            return period
        }
    }

    class Factory(private val songs: MediaSource.Factory, private val converted: MediaSource.Factory) : MediaSource.Factory by songs {
        override fun createMediaSource(mediaItem: MediaItem): MediaSource =
            CutSource((if (AudioStore.converted(mediaItem)) converted else songs).createMediaSource(mediaItem.cut()), mediaItem)
    }
}

/** The same song, starting and ending at these microseconds. The first [lead] are not heard. */
fun MediaItem.cut(start: Long = 0, end: Long? = null, lead: Long? = null): MediaItem = buildUpon().setTag(lead).setClippingConfiguration(
    MediaItem.ClippingConfiguration.Builder().setStartPositionUs(start).apply { if (end != null) setEndPositionUs(end) }.build(),
).build()
