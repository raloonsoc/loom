package loom.playback

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioManager
import androidx.core.content.ContextCompat
import java.io.IOException
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.merge
import loom.Act
import loom.Engine
import loom.Now
import loom.Order
import loom.SongPage
import loom.Upcoming
import loom.core.SubsonicClient.StarKind

/** Carries out orders on this device's player. [page] finds the songs of a list. */
class Desk(private val graph: Engine, private val page: suspend (String) -> SongPage) {
    private val playback get() = graph.playback
    private val audio = graph.app.getSystemService(Context.AUDIO_SERVICE) as AudioManager

    fun now(): Now {
        val queue = playback.queue.value
        val song = queue.current?.song
        val status = playback.status.value
        return Now(
            signedIn = graph.accounts.current.value != null, song = song, uid = queue.current?.uid ?: 0,
            playing = playback.playing.value,
            waiting = playback.playing.value && status != Status.Ready,
            position = playback.position, duration = playback.duration,
            favourite = song != null && song.id in graph.library.starredIds.value,
            shuffled = queue.shuffled, repeat = queue.repeat,
            volume = audio.getStreamVolume(AudioManager.STREAM_MUSIC), volumeMax = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC),
            problem = playback.problem.value ?: "Waiting for the connection".takeIf { status == Status.Reconnecting || status == Status.Offline },
        )
    }

    /** Something [now] tells may be different. */
    @OptIn(FlowPreview::class)
    val changes: Flow<Any?> = merge(
        playback.queue, playback.playing, playback.status, playback.moved, playback.problem, graph.library.starredIds,
        callbackFlow {
            val receiver = object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent) {
                    trySend(intent)
                }
            }
            ContextCompat.registerReceiver(graph.app, receiver, IntentFilter("android.media.VOLUME_CHANGED_ACTION"), ContextCompat.RECEIVER_EXPORTED)
            awaitClose { graph.app.unregisterReceiver(receiver) }
        },
    ).debounce(60)

    fun upcoming(): Upcoming {
        val queue = playback.queue.value
        val from = (queue.cursor - 3).coerceAtLeast(0)
        return Upcoming(queue.cursor - from, queue.items.drop(from).take(200))
    }

    suspend fun obey(order: Order) {
        when (order.act) {
            Act.Play -> playback.play()
            Act.Pause -> playback.pause()
            Act.Next -> playback.next()
            Act.Previous -> playback.previous()
            // The song may have changed while the finger was still moving.
            Act.Seek -> if (order.song == null || order.song.id == playback.queue.value.current?.song?.id) playback.seekTo(order.value)
            Act.Jump -> playback.jumpTo(order.value)
            Act.Remove -> playback.edit { it.remove(order.value) }
            Act.Enqueue -> order.song?.let { song -> playback.edit { it.addToQueue(listOf(song)) } }
            Act.Heart -> order.song?.takeIf { it.music }?.let { graph.library.setStarred(it.id, StarKind.Song, order.value == 1L) }
            Act.Shuffle -> playback.toggleShuffle()
            Act.Repeat -> playback.cycleRepeat()
            Act.Volume -> audio.setStreamVolume(AudioManager.STREAM_MUSIC, order.value.toInt(), 0)
            Act.Open, Act.Mix -> {
                val page = page(order.page ?: return)
                if (page.songs.isEmpty()) throw IOException("Nothing to play")
                if (order.act == Act.Mix) return playback.shuffleSongs(page.songs, page.name)
                // The list may have changed since it was shown.
                val id = order.song?.id
                val at = order.index.takeIf { id == null || page.songs.getOrNull(it)?.id == id } ?: page.songs.indexOfFirst { it.id == id }
                if (at < 0) throw IOException("That song is not in the list any more")
                playback.playSongs(page.songs, at, page.name)
            }
        }
    }
}
