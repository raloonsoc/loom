package bloom.playback

import android.content.Context
import android.os.Handler
import android.os.SystemClock
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.Renderer
import androidx.media3.exoplayer.RenderersFactory
import androidx.media3.exoplayer.audio.AudioRendererEventListener
import androidx.media3.exoplayer.audio.AudioTrackAudioOutputProvider
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.audio.DefaultAudioTrackBufferSizeProvider
import androidx.media3.exoplayer.audio.ForwardingAudioSink
import androidx.media3.exoplayer.audio.MediaCodecAudioRenderer
import androidx.media3.exoplayer.mediacodec.MediaCodecSelector
import androidx.media3.exoplayer.metadata.MetadataOutput
import androidx.media3.exoplayer.text.TextOutput
import androidx.media3.exoplayer.video.VideoRendererEventListener

/**
 * Prepares the sound in batches, so between them the processor can sleep for a second. By default it is done
 * in small pieces that keep waking it. Pausing, skipping and the volume still act at once.
 */
@OptIn(UnstableApi::class)
class Sound(private val context: Context) : RenderersFactory, Player.Listener {
    /** When the player last looked at how far the sound is, which it only does with each batch. */
    @Volatile private var lookedAt = 0L
    private var said = -1L
    private var saidAt = 0L

    override fun createRenderers(
        handler: Handler, video: VideoRendererEventListener, audio: AudioRendererEventListener, text: TextOutput, metadata: MetadataOutput,
    ): Array<Renderer> {
        val sizes = DefaultAudioTrackBufferSizeProvider.Builder()
            .setMinPcmBufferDurationUs(AHEAD).setTargetPcmBufferDurationUs(AHEAD).setMaxPcmBufferDurationUs(AHEAD).build()
        val output = AudioTrackAudioOutputProvider.Builder(context).setAudioTrackBufferSizeProvider(sizes).build()
        val sink = object : ForwardingAudioSink(DefaultAudioSink.Builder(context).setAudioOutputProvider(output).build()) {
            override fun getCurrentPositionUs(sourceEnded: Boolean) =
                super.getCurrentPositionUs(sourceEnded).also { lookedAt = SystemClock.elapsedRealtime() }
        }
        return arrayOf(MediaCodecAudioRenderer(context, MediaCodecSelector.DEFAULT, handler, audio, sink))
    }

    override fun onIsPlayingChanged(isPlaying: Boolean) {
        lookedAt = SystemClock.elapsedRealtime()
        said = -1
    }

    /** Where [player] is right now, in milliseconds. */
    fun position(player: Player): Long {
        val at = player.currentPosition
        if (!player.isPlaying) return at
        // The time is written just before the position, so it only counts once the position is a new one.
        if (at != said) {
            said = at
            saidAt = lookedAt
        }
        val now = at + (SystemClock.elapsedRealtime() - saidAt).coerceIn(0, LONGEST)
        val end = player.duration
        return if (end == C.TIME_UNSET) now else now.coerceAtMost(maxOf(end, at))
    }

    private companion object {
        /** Sound ready ahead of time, in microseconds. The player adds more when half of it has been heard. */
        const val AHEAD = 2_000_000
        const val LONGEST = 1500L
    }
}
