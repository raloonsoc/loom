package bloom.playback

import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import bloom.Engine
import bloom.core.Song
import kotlin.math.pow
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Plays a bit of one song after another without touching the queue or the history. What was playing goes on when it closes. */
@OptIn(UnstableApi::class)
class Taster(private val graph: Engine) {
    private val before = graph.playback.playing.value
    private var change: Job? = null
    private var song: String? = null
    private val player: ExoPlayer

    init {
        graph.playback.pause()
        val sources = DefaultMediaSourceFactory(DefaultDataSource.Factory(graph.app, graph.audio.source))
        val attributes = AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build()
        player = ExoPlayer.Builder(graph.app, sources).setAudioAttributes(attributes, true).setHandleAudioBecomingNoisy(true).build()
    }

    /** From well into the song, where it has already taken off. */
    fun play(new: Song) {
        if (new.id == song) return
        song = new.id
        change?.cancel()
        change = graph.scope.launch {
            glide(0f, 250)
            player.setMediaItem(graph.audio.item(new, -1), new.duration * 300L)
            player.prepare()
            player.play()
            while (player.playbackState != Player.STATE_READY) {
                // Without the song, silence.
                if (player.playerError != null) return@launch
                delay(50)
            }
            val gain = new.replayGain?.trackGain?.takeIf { graph.settings.levelVolume.value } ?: 0f
            glide(10f.pow(gain / 20).coerceIn(0.05f, 1f), 700)
        }
    }

    private suspend fun glide(to: Float, ms: Int) {
        val from = if (player.isPlaying || to > 0) player.volume else 0f
        val steps = ms / 25
        for (i in 1..steps) {
            player.volume = from + (to - from) * i / steps
            if (from != to) delay(25)
        }
    }

    fun pause() = player.pause()

    fun resume() = player.play()

    fun close() {
        change?.cancel()
        player.release()
        if (before) graph.playback.play()
    }
}
