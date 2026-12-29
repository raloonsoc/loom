package loom.playback

import android.net.Uri
import android.os.Looper
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.common.SimpleBasePlayer
import androidx.media3.common.util.UnstableApi
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import loom.core.QueueItem
import loom.core.Repeat

/** Shows [Playback] to the system as one ordinary player, whatever it does inside. */
@OptIn(UnstableApi::class)
class SessionPlayer(
    private val playback: Playback, private val cover: (String) -> Uri?, private val playChosen: () -> Unit = { },
) : SimpleBasePlayer(Looper.getMainLooper()) {
    fun refresh() = invalidateState()

    override fun getState(): State {
        val queue = playback.queue.value
        // Neighbours are enough for the controls, and a long queue would not fit between processes.
        val from = (queue.cursor - 1).coerceAtLeast(0)
        val shown = queue.items.subList(from, (queue.cursor + 30).coerceAtMost(queue.items.size))
        val status = playback.status.value
        val state = when {
            queue.isEmpty -> Player.STATE_IDLE
            status == Status.Ready || (status == Status.Idle && !playback.playing.value) -> Player.STATE_READY
            else -> Player.STATE_BUFFERING
        }
        return State.Builder().setAvailableCommands(if (queue.current?.song?.live == true) LIVE else COMMANDS)
            .setPlayWhenReady(playback.playing.value, PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
            .setPlaybackState(state)
            .setRepeatMode(
                when (queue.repeat) {
                    Repeat.Off -> REPEAT_MODE_OFF
                    Repeat.All -> REPEAT_MODE_ALL
                    Repeat.One -> REPEAT_MODE_ONE
                },
            )
            .setShuffleModeEnabled(queue.shuffled)
            .setPlaylist(shown.map { data(it, it.uid == queue.current?.uid) })
            .setCurrentMediaItemIndex(if (queue.isEmpty) C.INDEX_UNSET else queue.cursor - from)
            .setContentPositionMs { playback.position }
            .setContentBufferedPositionMs { playback.buffered }
            .build()
    }

    private fun data(item: QueueItem, current: Boolean): MediaItemData {
        val song = item.song
        val metadata = MediaMetadata.Builder().setTitle(song.title).setArtist(song.subtitle).setAlbumTitle(song.album)
            .setArtworkUri(song.coverArt?.let(cover)).setIsPlayable(true).setIsBrowsable(false).build()
        val ms = if (current) playback.duration else song.duration * 1000L
        return MediaItemData.Builder(item.uid)
            .setMediaItem(MediaItem.Builder().setMediaId(song.id).setMediaMetadata(metadata).build())
            .setMediaMetadata(metadata).setDurationUs(if (ms > 0) ms * 1000 else C.TIME_UNSET).setIsSeekable(!song.live).build()
    }

    override fun handleSetMediaItems(mediaItems: List<MediaItem>, startIndex: Int, startPositionMs: Long) = done(playChosen)

    override fun handleSetPlayWhenReady(playWhenReady: Boolean) = done { if (playWhenReady) playback.play() else playback.pause() }

    override fun handlePrepare() = done { }

    override fun handleStop() = done { playback.pause() }

    override fun handleRelease() = done { }

    override fun handleSetRepeatMode(repeatMode: Int) = done {
        playback.setRepeat(
            when (repeatMode) {
                REPEAT_MODE_ONE -> Repeat.One
                REPEAT_MODE_ALL -> Repeat.All
                else -> Repeat.Off
            },
        )
    }

    override fun handleSetShuffleModeEnabled(shuffleModeEnabled: Boolean) = done {
        if (shuffleModeEnabled != playback.queue.value.shuffled) playback.toggleShuffle()
    }

    override fun handleSeek(mediaItemIndex: Int, positionMs: Long, seekCommand: Int) = done {
        when (seekCommand) {
            COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM -> playback.next()
            COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> playback.previous()
            else -> {
                val queue = playback.queue.value
                val from = (queue.cursor - 1).coerceAtLeast(0)
                val target = queue.items.getOrNull(from + mediaItemIndex)
                if (target == null || target.uid == queue.current?.uid) playback.seekTo(if (positionMs == C.TIME_UNSET) 0 else positionMs)
                else playback.jumpTo(target.uid)
            }
        }
    }

    private inline fun done(work: () -> Unit): ListenableFuture<*> {
        work()
        return Futures.immediateVoidFuture()
    }

    private companion object {
        val COMMANDS = Player.Commands.Builder().addAll(
            COMMAND_PLAY_PAUSE, COMMAND_PREPARE, COMMAND_STOP, COMMAND_RELEASE,
            COMMAND_SEEK_TO_DEFAULT_POSITION, COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM, COMMAND_SEEK_TO_MEDIA_ITEM,
            COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM,
            COMMAND_SET_REPEAT_MODE, COMMAND_SET_SHUFFLE_MODE, COMMAND_SET_MEDIA_ITEM, COMMAND_CHANGE_MEDIA_ITEMS,
            COMMAND_GET_CURRENT_MEDIA_ITEM, COMMAND_GET_TIMELINE, COMMAND_GET_METADATA, COMMAND_GET_AUDIO_ATTRIBUTES,
        ).build()
        val LIVE = COMMANDS.buildUpon().remove(COMMAND_SEEK_IN_CURRENT_MEDIA_ITEM).build()
    }
}
