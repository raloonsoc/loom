package loom.playback

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.media.AudioManager
import android.net.Uri
import android.os.IBinder
import android.os.SystemClock
import android.view.KeyEvent
import androidx.annotation.OptIn
import androidx.core.content.edit
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.Tracks
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.exoplayer.upstream.DefaultLoadErrorHandlingPolicy
import androidx.media3.extractor.DefaultExtractorsFactory
import java.io.IOException
import java.time.OffsetDateTime
import java.time.format.DateTimeParseException
import java.util.WeakHashMap
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.roundToLong
import kotlin.math.sin
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.serializer
import loom.Engine
import loom.core.Came
import loom.core.Join
import loom.core.Left
import loom.core.PlayQueue
import loom.core.QueueItem
import loom.core.Repeat
import loom.core.ServerException
import loom.core.ServerQueue
import loom.core.Shuffle
import loom.core.Song
import loom.core.SubsonicClient
import loom.core.qualityOf
import loom.data.Account
import loom.data.Link

enum class Status { Idle, Loading, Ready, Reconnecting, Offline }

@Serializable
data class SavedQueue(val queue: PlayQueue, val position: Long = 0)

/**
 * The player. [queue] says what plays; an ExoPlayer ("deck") only ever holds the current song and,
 * near the end, the following one. A second deck exists only while two songs overlap.
 *
 * Everything here runs on the main thread and works without any screen.
 */
@OptIn(UnstableApi::class)
class Playback(private val graph: Engine) {
    private val context get() = graph.app
    private val scope get() = graph.scope
    private val settings get() = graph.settings
    private val prefs = context.getSharedPreferences("playback", Context.MODE_PRIVATE)

    private val queueState = MutableStateFlow(PlayQueue())
    private val playState = MutableStateFlow(false)
    private val statusState = MutableStateFlow(Status.Idle)
    private val remoteState = MutableStateFlow<ServerQueue?>(null)
    private val parkedState = MutableStateFlow<SavedQueue?>(null)
    private val moves = MutableStateFlow(0)
    private val problems = MutableStateFlow<String?>(null)
    private val qualityState = MutableStateFlow<String?>(null)

    val queue: StateFlow<PlayQueue> get() = queueState
    /** What the user asked for: true while buffering too. */
    val playing: StateFlow<Boolean> get() = playState
    val status: StateFlow<Status> get() = statusState
    /** A newer queue left by another device, waiting for the user to take it or not. */
    val remote: StateFlow<ServerQueue?> get() = remoteState
    /** The phone's own queue, set aside after continuing another device's. */
    val parked: StateFlow<SavedQueue?> get() = parkedState
    /** Changes when the position jumps within a song. */
    val moved: StateFlow<Int> get() = moves
    val problem: StateFlow<String?> get() = problems
    /** Two songs are being mixed right now. */
    val mixing: StateFlow<Boolean> get() = mixState
    /** Of what is heard, or null if it is not the file of the server or nothing is known about it. */
    val quality: StateFlow<String?> get() = qualityState

    /** Told about anything the lock screen and other controllers should show. */
    var onChange: () -> Unit = {}

    private val attributes = AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build()
    private var deck: ExoPlayer? = null
    private var nextDeck: ExoPlayer? = null
    private var fading: Fade? = null
    private var planned: PlayQueue? = null
    private var account: Account? = null
    private var heard = emptyMap<String, Long>()
    private var listen: Listen? = null
    private var mix: Mixing? = null
    /** A mix that is over, but whose second song is still getting back to its own volume. */
    private var easing: Mixing? = null
    private val mixState = MutableStateFlow(false)
    /** A song and what could follow it, when the server said that nothing fits. */
    private val refused = mutableSetOf<Pair<String, String>>()

    private var endJob: Job? = null
    private var mixJob: Job? = null
    private var tuneJob: Job? = null
    private var mixPair: Pair<Long, Long>? = null
    private var preloadJob: Job? = null
    private var troubleJob: Job? = null
    private var saveJob: Job? = null
    private var beatJob: Job? = null
    private var pushJob: Job? = null
    private var restoreJob: Job? = null
    private var holdJob: Job? = null
    private var unplayable = 0
    private var secondChance: String? = null

    init {
        scope.launch {
            graph.network.link.collect { link ->
                // Connections opened on the previous network would only hang.
                graph.http.connectionPool.evictAll()
                if (link != Link.None) {
                    if (troubled) retry()
                    graph.plays.send()
                } else if (statusState.value == Status.Loading && playState.value) {
                    trouble()
                }
            }
        }
        scope.launch {
            combine(settings.crossfadeSeconds.flow, settings.levelVolume.flow, settings.autoMix.flow) { _, _, _ -> }.drop(1).collect {
                if (!inJoin) {
                    dropMix()
                    easing = null
                    deck?.volume = level(queueState.value.current?.song)
                    dropNext()
                    watchEnd()
                    findMix()
                }
            }
        }
    }

    // region Accounts and restoring

    fun switchTo(new: Account?) {
        if (new?.key == account?.key) return
        if (account != null) {
            stopEverything()
            remoteState.value = null
        }
        account = new ?: return
        restoreJob = scope.launch {
            val saved = graph.files.read<SavedQueue>(new.key, "queue")
            parkedState.value = graph.files.read(new.key, "parked")
            applySaved(new, saved)
            heard = graph.plays.lastHeard(new, System.currentTimeMillis() - 7 * DAY)
        }
    }

    /** Signing out: nothing of [old] may be written after this. */
    fun leave(old: Account) {
        if (account?.key != old.key) return
        listen = null
        stopEverything()
        account = null
    }

    /** For a play button pressed outside the app, which cannot wait. */
    fun restoreNow() {
        val current = graph.accounts.current.value ?: return
        if (!queueState.value.isEmpty) return
        account = current
        // Nobody has opened the app, and this is where it says whether the server can mix.
        if (settings.autoMix.value && !graph.watch) graph.library.switchTo(current)
        applySaved(current, graph.files.readNow(current.key, "queue", serializer<SavedQueue>()))
    }

    private fun applySaved(forAccount: Account, saved: SavedQueue?) {
        if (saved == null || account?.key != forAccount.key || !queueState.value.isEmpty) return
        val uid = prefs.getLong("uid.${forAccount.key}", -1)
        val exact = saved.queue.current?.uid == uid
        load(saved.queue, if (exact) prefs.getLong("position.${forAccount.key}", 0) else 0, play = false)
    }

    private fun stopEverything() {
        endListen()
        savePosition()
        endFade()
        forgetMix()
        listOf(endJob, preloadJob, troubleJob, saveJob, beatJob, pushJob, restoreJob).forEach { it?.cancel() }
        nextDeck?.release()
        nextDeck = null
        deck?.release()
        deck = null
        queueState.value = PlayQueue()
        planned = null
        playState.value = false
        qualityState.value = null
        statusState.value = Status.Idle
        parkedState.value = null
        refused.clear()
        onChange()
    }

    // endregion
    // region Commands

    private val live get() = queueState.value.current?.song?.live == true

    val position: Long
        get() {
            val at = deck?.let { if (it.currentMediaItem != null) it.now else null } ?: 0
            val mix = mix?.takeIf { inJoin } ?: return at
            val join = mix.join
            return if (mix.dropped) ((join.enter - join.length) * 1000).toLong().plus(at).coerceAtLeast(0)
            else ((join.leave * 1000).toLong() + at).coerceAtMost(mix.total)
        }
    val buffered: Long get() = if (inJoin) position else deck?.bufferedPosition ?: 0
    /** 0 when it has none. */
    val duration: Long
        get() = if (live) 0 else mix?.let { if (it.dropped) null else it.total } ?: deck?.duration?.takeIf { !inJoin }?.takeIf { it != C.TIME_UNSET && it > 0 } ?: ((queueState.value.current?.song?.duration ?: 0) * 1000L)

    fun playSongs(songs: List<Song>, start: Int, source: String?) {
        if (songs.isEmpty()) return
        val old = queueState.value
        var new = PlayQueue.of(songs, start, source, old.repeat)
        if (old.shuffled) new = new.shuffle(::order)
        replace(new, Came.Chosen)
    }

    fun shuffleSongs(songs: List<Song>, source: String?) {
        if (songs.isNotEmpty()) replace(PlayQueue.shuffled(songs, source, queueState.value.repeat, ::order))
    }

    private fun replace(new: PlayQueue, came: Came = Came.Next) {
        remoteState.value = null
        anew()
        load(new, 0, play = true, came)
    }

    /** Asked for by hand, so songs that failed before are tried again. */
    private fun anew() {
        unplayable = 0
        secondChance = null
    }

    fun snapshot() = SavedQueue(queueState.value, position)

    /** Goes back to an earlier queue. The song playing is not interrupted if it is the same one. */
    fun restore(saved: SavedQueue) {
        val same = saved.queue.current?.uid == queueState.value.current?.uid &&
            saved.queue.current?.song?.id == queueState.value.current?.song?.id
        if (same) edit { saved.queue } else load(saved.queue, saved.position, playState.value)
    }

    /** Goes on with what another device was playing. */
    fun take(saved: SavedQueue, play: Boolean) {
        if (!saved.queue.isEmpty) load(saved.queue, saved.position, play, Came.Chosen)
    }

    fun edit(change: (PlayQueue) -> PlayQueue) {
        val old = queueState.value
        val new = change(old)
        if (new == old) return
        if (new.current?.uid != old.current?.uid || old.isEmpty) return load(new, 0, play = playState.value || old.isEmpty)
        queueState.value = new
        queueChanged()
    }

    fun toggleShuffle() = edit { if (it.shuffled) it.unshuffle() else it.shuffle(::order) }

    fun cycleRepeat() = edit { it.copy(repeat = Repeat.entries[(it.repeat.ordinal + 1) % Repeat.entries.size]) }

    fun setRepeat(repeat: Repeat) = edit { it.copy(repeat = repeat) }

    fun jumpTo(uid: Long) {
        anew()
        load(queueState.value.jumpTo(uid), 0, play = true, Came.Chosen)
    }

    fun toggle() = if (playState.value) pause() else play()

    fun play() {
        val deck = deck ?: return
        if (queueState.value.isEmpty) return
        remoteState.value = null
        anew()
        wake()
        if (deck.playbackState == Player.STATE_ENDED) deck.seekTo(0)
        ready(deck)
        deck.play()
    }

    fun pause() {
        endFade()
        deck?.pause()
    }

    /** A station is not taken up where it was left: it goes on without its listeners. */
    private fun ready(deck: ExoPlayer) {
        if (deck.playbackState != Player.STATE_IDLE) return
        if (live) deck.seekTo(0)
        deck.prepare()
    }

    fun seekTo(ms: Long) {
        if (live) return
        endFade()
        val to = ms.coerceIn(0, duration)
        val mix = mix
        if (mix != null && inJoin) {
            leaveJoin(to)
        } else {
            if (mix != null && to > mix.join.leave * 1000 - 12_000) dropMix()
            easing = null
            deck?.volume = level(queueState.value.current?.song)
            deck?.seekTo(to)
        }
        savePosition()
        watchEnd()
        findMix()
        tune()
        moves.value++
        onChange()
    }

    fun next() {
        val new = queueState.value.next(::order) ?: return
        load(new, 0, playState.value, left = Left.Skipped)
    }

    fun previous() {
        val new = queueState.value.previous()
        if (new == null || (position >= 3000 && !live)) {
            if (position >= 20_000) listen?.restarted()
            seekTo(0)
        } else {
            // The first press only started the song again on the way to the one before.
            listen?.notRestarted()
            load(new, 0, playState.value, Came.Back)
        }
    }

    fun dismissProblem() {
        problems.value = null
    }

    // endregion
    // region Decks

    private fun newDeck(focus: Boolean): ExoPlayer {
        val load = DefaultLoadControl.Builder().setBufferDurationsMs(120_000, 300_000, 500, 1500)
            .setTargetBufferBytes((if (graph.watch) 12 else 32) * 1024 * 1024).setPrioritizeTimeOverSizeThresholds(false).build()
        // Files already on this phone are read as they are; only what comes from the server is worth caching.
        val files = DefaultDataSource.Factory(context, graph.audio.player)
        val sources = DefaultMediaSourceFactory(files).setLoadErrorHandlingPolicy(DefaultLoadErrorHandlingPolicy(1))
        // The server does not say how long what it converts is, but every second takes the same.
        val converted = DefaultMediaSourceFactory(files, DefaultExtractorsFactory().setConstantBitrateSeekingAlwaysEnabled(true))
            .setLoadErrorHandlingPolicy(DefaultLoadErrorHandlingPolicy(1))
        val sound = Sound(context)
        return ExoPlayer.Builder(context, sound, CutSource.Factory(sources, converted)).setLoadControl(load)
            .setAudioAttributes(attributes, focus).setHandleAudioBecomingNoisy(focus)
            .setWakeMode(C.WAKE_MODE_LOCAL).build().apply {
                sounds[this] = sound
                addListener(sound)
                // Full-power Wi-Fi only while something is arriving; most of a song plays from memory.
                addListener(object : Player.Listener {
                    override fun onIsLoadingChanged(isLoading: Boolean) =
                        setWakeMode(if (isLoading) C.WAKE_MODE_NETWORK else C.WAKE_MODE_LOCAL)
                })
            }
    }

    private val sounds = WeakHashMap<ExoPlayer, Sound>()
    private val ExoPlayer.now: Long get() = sounds[this]?.position(this) ?: currentPosition

    private fun mainDeck() = deck ?: newDeck(focus = true).also {
        it.addListener(events)
        deck = it
    }

    private fun load(new: PlayQueue, startMs: Long, play: Boolean, came: Came = Came.Next, left: Left = Left.Changed) {
        val current = new.current ?: return
        endListen(left)
        endFade()
        endTrouble()
        forgetMix()
        preloadJob?.cancel()
        val deck = mainDeck()
        queueState.value = new
        if (play) wake()
        // The following song may already be loaded, and then it starts at once.
        if (startMs == 0L && deck.nextItem()?.mediaId == "${current.uid}") {
            deck.seekToNextMediaItem()
            deck.removeMediaItem(0)
        } else {
            deck.setMediaItem(graph.audio.item(current.song, current.uid), if (live) 0 else startMs)
        }
        deck.repeatMode = Player.REPEAT_MODE_OFF
        deck.volume = level(current.song)
        // A restored queue waits, paused, without using the network.
        if (play) {
            deck.prepare()
            deck.play()
        }
        songStarted(came)
        queueChanged()
    }

    private fun ExoPlayer.nextItem(): MediaItem? = if (mediaItemCount > 1) getMediaItemAt(1) else null

    private fun level(song: Song?): Float {
        val gain = song?.replayGain?.trackGain ?: return 1f
        if (!settings.levelVolume.value) return 1f
        return 10f.pow(gain / 20f).coerceIn(0.05f, 1f)
    }

    private fun findQuality() {
        val current = queueState.value.current
        val item = deck?.currentMediaItem?.takeIf { it.mediaId == "${current?.uid}" && graph.audio.original(it) }
        qualityState.value = if (current == null || item == null) null else qualityOf(current.song, deck?.heard)
    }

    /** The type of what sounds, once the player has opened it. */
    private val ExoPlayer.heard
        get() = currentTracks.groups.firstOrNull { it.type == C.TRACK_TYPE_AUDIO && it.isSelected }?.let { group ->
            (0 until group.length).firstOrNull(group::isTrackSelected)?.let { group.getTrackFormat(it).sampleMimeType }
        }

    private fun queueChanged() {
        val queue = queueState.value.goRound(::order)
        queueState.value = queue
        planned = queue.afterEnd(::order)
        if (planned?.current?.uid != mix?.b && mix?.dropped == false) dropMix()
        deck?.repeatMode = if (queue.repeat == Repeat.One && mix == null && !live) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
        findQuality()
        dropNext()
        watchEnd()
        findMix()
        preload()
        saveSoon()
        pushSoon()
        onChange()
    }

    private fun dropNext() {
        if (mix != null) return
        val wanted = planned?.current
        val deck = deck ?: return
        val loaded = deck.nextItem()
        if (loaded != null && (loaded.mediaId != "${wanted?.uid}" || crossfadeMs() > 0)) deck.removeMediaItem(1)
        nextDeck?.let {
            if (it.currentMediaItem?.mediaId != "${wanted?.uid}" || crossfadeMs() == 0L) {
                it.release()
                nextDeck = null
            }
        }
    }

    /** Sleeps until the end is near and only then prepares what follows. */
    private fun watchEnd() {
        endJob?.cancel()
        if (mix != null || !playState.value || live || queueState.value.repeat == Repeat.One) return
        endJob = scope.launch {
            while (true) {
                val deck = deck ?: return@launch
                val next = planned?.current ?: return@launch
                val fade = crossfadeMs()
                val total = duration
                if (total == 0L || deck.playbackState != Player.STATE_READY) {
                    delay(1000)
                    continue
                }
                val left = total - deck.now
                if (fade == 0L) {
                    if (left > NEAR_END && !graph.audio.onPhone(next.song)) {
                        delay((left - NEAR_END).coerceAtMost(20_000))
                        continue
                    }
                    if (deck.nextItem() == null) deck.addMediaItem(graph.audio.item(next.song, next.uid))
                    return@launch
                }
                if (left <= fade + 10_000 && nextDeck == null) {
                    nextDeck = newDeck(focus = false).apply {
                        setMediaItem(graph.audio.item(next.song, next.uid))
                        prepare()
                    }
                }
                if (left <= fade && nextDeck?.playbackState == Player.STATE_READY) {
                    overlap(left)
                    return@launch
                }
                delay(if (left > fade + 10_000) left - fade - 10_000 else (left - fade).coerceIn(50, 1000))
            }
        }
    }

    /** Short songs get a shorter overlap, so no more than a third of a song is spent fading. */
    private fun crossfadeMs(): Long {
        if (listOf(queueState.value.current, planned?.current).any { it?.song?.music == false }) return 0
        val chosen = settings.crossfadeSeconds.value
        // With AutoMix, songs that do not fit still overlap, except within an album.
        val wanted = 1000L * if (chosen == 0 && autoMix && !inARow(queueState.value.current?.song, planned?.current?.song)) PLAIN_FADE else chosen
        val shortest = minOf(duration, (planned?.current?.song?.duration ?: 0) * 1000L)
        return if (shortest > 0) minOf(wanted, shortest / 3) else wanted
    }

    private class Fade(val out: ExoPlayer, val from: Float, val job: Job)

    private fun overlap(ms: Long) {
        val old = deck ?: return
        val new = nextDeck ?: return
        val queue = planned ?: return
        endListen(Left.Finished)
        endFade()
        nextDeck = null
        old.removeListener(events)
        // Only one deck may hold the audio focus, or they would silence each other.
        old.setAudioAttributes(attributes, false)
        old.setHandleAudioBecomingNoisy(false)
        new.setAudioAttributes(attributes, true)
        new.setHandleAudioBecomingNoisy(true)
        new.addListener(events)
        deck = new
        queueState.value = queue
        val from = old.volume
        val to = level(queue.current?.song)
        new.volume = 0f
        new.play()
        val job = scope.launch {
            val start = SystemClock.elapsedRealtime()
            while (true) {
                val t = ((SystemClock.elapsedRealtime() - start).toFloat() / ms).coerceAtMost(1f)
                old.volume = from * cos(t * PI.toFloat() / 2)
                new.volume = to * sin(t * PI.toFloat() / 2)
                if (t == 1f) break
                delay(30)
            }
            old.release()
            fading = null
        }
        fading = Fade(old, to, job)
        songStarted()
        queueChanged()
        checkSound()
    }

    private fun endFade() {
        val fade = fading ?: return
        fading = null
        fade.job.cancel()
        fade.out.release()
        deck?.volume = fade.from
    }

    // endregion
    // region AutoMix

    /** The first song is cut short, a piece made by the server follows it, and then the second one, already started. */
    private class Mixing(val b: Long, val join: Join, val levels: Join.Levels, val total: Long) {
        /** The second song has taken over. */
        var dropped = false
    }

    private val autoMix get() = settings.autoMix.value && !graph.watch && graph.library.canMix.value
    private val inJoin get() = mix != null && deck?.currentMediaItem?.mediaId == JOIN

    private fun inARow(a: Song?, b: Song?) = sameAlbum(a?.albumId, b?.albumId) && !queueState.value.shuffled &&
        a?.track != null && b?.track == a.track?.plus(1)

    private fun sameAlbum(a: String?, b: String?) = a != null && b != null && (a == b || graph.library.albumOf(a) == graph.library.albumOf(b))

    /** Finds out, soon after a song starts, whether it can be mixed with the next one. While shuffling, one that can may go first. */
    private fun findMix() {
        val queue = queueState.value
        val a = queue.current ?: return
        val b = planned?.current
        val pair = b?.let { a.uid to it.uid }
        if (mixJob?.isActive == true && mixPair == pair) return
        mixJob?.cancel()
        if (b == null || b.uid == a.uid || mix != null || !autoMix || !playState.value || !a.song.music || !b.song.music) return
        val loose = queue.loose.take(LOOK_AHEAD).filter { it.song.music }
        val choice = a.song.id to (loose.ifEmpty { listOf(b) }.joinToString { it.song.id })
        if (choice in refused || graph.network.link.value == Link.None) return
        val client = account?.let(graph.accounts::client) ?: return
        mixPair = pair
        mixJob = scope.launch {
            // Songs that are only passed over ask nothing.
            delay(3000)
            try {
                val known = graph.joins.known(a.song.id, b.song.id)
                if (known == null && loose.isNotEmpty()) {
                    val says = client.mixes(a.song.id, loose.map { it.song.id })
                    val best = loose.find { says[it.song.id] == SubsonicClient.MIXES }
                    if (best == null) {
                        if ("wait" !in says.values) refused += choice
                        return@launch
                    }
                    if (best.uid != b.uid) {
                        // The queue may have changed while the server answered.
                        val sooner = queueState.value.bringNext(best.uid)
                        if (sooner == queueState.value) return@launch
                        mixPair = null
                        queueState.value = sooner
                        return@launch queueChanged()
                    }
                }
                if (inARow(a.song, b.song)) return@launch
                val ready = known ?: graph.joins.find(client, a.song.id, b.song.id) ?: return@launch
                while (fading != null || deck?.playbackState != Player.STATE_READY) delay(500)
                startMix(a, b, ready)
            } catch (error: ServerException) {
                // Below -500 it is only having a bad moment.
                if (error.code > -500) refused += choice
            } catch (_: IOException) {
                // Then this time the songs just overlap.
            }
        }
    }

    private fun startMix(a: QueueItem, b: QueueItem, ready: Joins.Ready) {
        val deck = deck ?: return
        val item = deck.currentMediaItem ?: return
        val join = ready.join
        val levels = join.levels(level(a.song), level(b.song))
        val left = join.leave * 1000 - deck.now
        if (item.mediaId != "${a.uid}" || deck.duration < join.leave * 1000 || left < 5000 + levels.ahead * 1000) return
        endJob?.cancel()
        nextDeck?.release()
        nextDeck = null
        deck.removeMediaItems(1, deck.mediaItemCount)
        mix = Mixing(b.uid, join, levels, deck.duration)
        // Audio comes in blocks; asking for one a little early never takes the one before.
        deck.replaceMediaItem(0, item.cut(end = join.leave.micros() - 1000))
        deck.addMediaItem(MediaItem.Builder().setMediaId(JOIN).setUri(Uri.fromFile(ready.file)).build())
        deck.addMediaItem(graph.audio.item(b.song, b.uid).cut(start = (join.enter - join.lead).micros() - 1000, lead = join.lead.micros()))
        tune()
    }

    private fun Double.micros() = (this * 1_000_000).roundToLong()

    /** Keeps the volume where the mix needs it and notices when the second song takes over. */
    private fun tune() {
        tuneJob?.cancel()
        if (mix == null && easing == null) return
        tuneJob = scope.launch {
            do {
                val wait = tuneNow() ?: break
                delay(wait)
            } while (playState.value)
        }
    }

    /** Returns when to look again. */
    private fun tuneNow(): Long? {
        val deck = deck ?: return null
        val at = deck.now / 1000.0
        if (inJoin) {
            val mix = mix ?: return null
            if (!mix.dropped && at >= mix.join.drop) drop(mix)
            if (this.mix !== mix) return null
            deck.volume = mix.levels.inside(at)
            val middle = at > mix.join.glide && at < mix.join.length - mix.join.glide - 0.25
            return if (!middle) 30 else if (mix.dropped) 250 else ((mix.join.drop - at) * 1000).toLong().coerceIn(20, 250)
        }
        easing?.let {
            deck.volume = it.levels.second(at)
            if (at < it.join.enter + it.levels.after) return 50
            easing = null
        }
        val mix = mix ?: return null
        deck.volume = mix.levels.first(at)
        if (mix.levels.ahead == 0.0) return null
        return ((mix.join.leave - mix.levels.ahead - at) * 1000).toLong().coerceAtLeast(50)
    }

    private fun drop(mix: Mixing) {
        val new = planned
        if (new?.current?.uid == mix.b) {
            mix.dropped = true
            endListen(Left.Finished)
            queueState.value = new
            songStarted()
            queueChanged()
        } else if (new != null) {
            // The second song was taken off meanwhile.
            load(new, 0, play = true, left = Left.Finished)
        } else {
            leaveJoin(0)
            deck?.pause()
        }
    }

    /** Before it begins, a mix can be undone without a sound. */
    private fun dropMix() {
        mix ?: return
        if (inJoin) return
        forgetMix()
        val deck = deck ?: return
        deck.removeMediaItems(1, deck.mediaItemCount)
        deck.currentMediaItem?.let { deck.replaceMediaItem(0, it.cut()) }
        deck.volume = level(queueState.value.current?.song)
    }

    /** Goes back to the song alone, in the middle of a mix. */
    private fun leaveJoin(ms: Long) {
        val current = queueState.value.current ?: return
        forgetMix()
        reload(current, ms)
    }

    private fun reload(current: QueueItem, ms: Long) {
        val deck = deck ?: return
        deck.setMediaItem(graph.audio.item(current.song, current.uid), ms)
        deck.volume = level(current.song)
        deck.repeatMode = if (queueState.value.repeat == Repeat.One) Player.REPEAT_MODE_ONE else Player.REPEAT_MODE_OFF
        deck.prepare()
    }

    private fun forgetMix() {
        mix = null
        easing = null
        mixState.value = false
        mixJob?.cancel()
        tuneJob?.cancel()
    }

    private fun mixMoved(item: MediaItem?, mix: Mixing) {
        if (item?.mediaId == JOIN) {
            mixState.value = true
            return tune()
        }
        if (!mix.dropped) drop(mix)
        if (this.mix !== mix) return
        this.mix = null
        easing = mix
        mixState.value = false
        deck?.removeMediaItems(0, 2)
        // If it repeats, it does so from its beginning.
        if (item != null) deck?.replaceMediaItem(0, item.cut())
        queueChanged()
        tune()
    }

    // endregion

    private val events = object : Player.Listener {
        override fun onMediaItemTransition(item: MediaItem?, reason: Int) {
            val mix = mix
            if (mix != null && reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) return mixMoved(item, mix)
            when (reason) {
                Player.MEDIA_ITEM_TRANSITION_REASON_REPEAT -> {
                    endListen(Left.Finished)
                    songStarted()
                }
                Player.MEDIA_ITEM_TRANSITION_REASON_AUTO -> {
                    val new = planned ?: return
                    endListen(Left.Finished)
                    queueState.value = new
                    deck?.removeMediaItem(0)
                    deck?.volume = level(new.current?.song)
                    songStarted()
                    queueChanged()
                }
            }
        }

        override fun onTracksChanged(tracks: Tracks) {
            findQuality()
            checkSound()
        }

        override fun onPlaybackStateChanged(state: Int) {
            when (state) {
                Player.STATE_READY -> {
                    endTrouble()
                    unplayable = 0
                    statusState.value = Status.Ready
                    watchEnd()
                    findMix()
                    preload()
                }
                Player.STATE_BUFFERING -> {
                    if (!troubled) statusState.value = Status.Loading
                    if (!graph.connected && playState.value && queueState.value.current?.let { graph.audio.onPhone(it.song) } == false) trouble()
                }
                Player.STATE_ENDED -> songEnded()
                else -> if (!troubled) statusState.value = Status.Idle
            }
            onChange()
        }

        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            playState.value = playWhenReady
            watchEnd()
            findMix()
            tune()
            if (playWhenReady) {
                beat()
                preload()
            } else {
                beatJob?.cancel()
                endFade()
                if (live) {
                    endTrouble()
                    deck?.stop()
                    statusState.value = Status.Idle
                }
                savePosition()
                pushNow()
            }
            onChange()
        }

        override fun onIsPlayingChanged(isPlaying: Boolean) {
            listen?.running(isPlaying)
        }

        override fun onPlayerError(error: PlaybackException) = failed(error)
    }

    private fun songEnded() {
        if (live) {
            // Only the connection ended.
            trouble()
            deck?.stop()
            return
        }
        val new = planned
        if (new != null) return load(new, 0, play = true)
        endListen()
        deck?.pause()
        deck?.seekTo(0)
        listen = queueState.value.current?.takeIf { !it.song.live }?.let { Listen(it.song, Came.Next) }
    }

    // endregion
    // region Trouble with the connection

    private var troubled = false

    /** A song in a format that this phone does not know does not fail: it goes on in silence. */
    private fun checkSound() {
        val tracks = deck?.currentTracks ?: return
        if (!tracks.containsType(C.TRACK_TYPE_AUDIO) || tracks.isTypeSupported(C.TRACK_TYPE_AUDIO)) return
        if (!convert()) giveUp()
    }

    /** False if the server already converts the song. */
    private fun convert(): Boolean {
        val current = queueState.value.current?.takeIf { graph.audio.convert(it.song) } ?: return false
        reload(current, position)
        return true
    }

    /** False if what failed is already the original. */
    private fun leaveAsItIs(): Boolean {
        if (deck?.currentMediaItem?.let(AudioStore::converted) != true) return false
        val current = queueState.value.current?.takeIf { graph.audio.leave(it.song) } ?: return false
        reload(current, position)
        return true
    }

    private fun failed(error: PlaybackException) {
        mix?.takeIf { inJoin }?.let { mix ->
            val at = position
            // Its file is on this phone, so another try would end the same way.
            graph.joins.spoiled(mix.join)
            return leaveJoin(at)
        }
        val connection = error.errorCode in setOf(
            PlaybackException.ERROR_CODE_IO_UNSPECIFIED,
            PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_FAILED,
            PlaybackException.ERROR_CODE_IO_NETWORK_CONNECTION_TIMEOUT,
            PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS,
            PlaybackException.ERROR_CODE_TIMEOUT,
        )
        // A server that cannot convert says so, and waiting for it would be for nothing.
        val refused = error.errorCode == PlaybackException.ERROR_CODE_IO_BAD_HTTP_STATUS && deck?.currentMediaItem?.let(AudioStore::converted) == true
        if (connection && !refused) return trouble()
        val song = queueState.value.current?.song
        // A song sometimes fails once and works the next time, and what was kept of one may be spoiled.
        if (song != null && secondChance != song.id) {
            secondChance = song.id
            scope.launch {
                graph.audio.forget(song)
                if (queueState.value.current?.song?.id == song.id) retry()
            }
            return
        }
        if (!leaveAsItIs() && !convert()) giveUp()
    }

    private fun giveUp() {
        problems.value = "Couldn't play “${queueState.value.current?.song?.title.orEmpty()}”"
        val new = queueState.value.next(::order)
        // One bad file is skipped; several in a row mean something else is wrong.
        if (new != null && playState.value && ++unplayable < 4) load(new, 0, play = true) else deck?.pause()
    }

    private fun trouble() {
        if (troubled) return
        troubled = true
        statusState.value = Status.Reconnecting
        onChange()
        troubleJob = scope.launch {
            val limit = settings.retrySeconds.value * 1000L
            val start = SystemClock.elapsedRealtime()
            while (SystemClock.elapsedRealtime() - start < limit) {
                delay(minOf(2000L, limit))
                retry()
            }
            val next = planned
            val song = next?.current?.song
            if (settings.skipWhenOffline.value && playState.value && song != null &&
                next.current?.uid != queueState.value.current?.uid && graph.audio.onPhone(song)
            ) {
                load(next, 0, play = true)
                return@launch
            }
            statusState.value = Status.Offline
            onChange()
            // The network coming back also triggers this at once; the slow loop covers a server that was down.
            var wait = 15_000L
            while (true) {
                delay(wait)
                if (playState.value) retry()
                wait = (wait * 2).coerceAtMost(120_000)
            }
        }
    }

    private fun retry() {
        if (live && !playState.value) return
        deck?.let(::ready)
    }

    private fun endTrouble() {
        troubled = false
        troubleJob?.cancel()
        troubleJob = null
    }

    // endregion
    // region Preloading

    private fun preload() {
        preloadJob?.cancel()
        if (!settings.preload.value || !playState.value || live) return
        preloadJob = scope.launch {
            // The song that is playing comes first.
            do {
                delay(3000)
                val ready = deck?.let { it.playbackState == Player.STATE_READY && it.bufferedPosition >= minOf(it.duration - 1000, it.now + 60_000) }
            } while (ready != true)
            queueState.value.upcoming.take(if (graph.watch) 6 else 3).forEachIndexed { i, item ->
                graph.audio.preload(item.song)
                if (i == 0) watchEnd()
            }
        }
    }

    // endregion
    // region Listening history and saving

    private class Listen(val song: Song, val came: Came) {
        val startedAt = System.currentTimeMillis()
        private var since: Long? = null
        private var total = 0L
        private var restartedAt = 0L
        var again = 0
            private set

        fun restarted() {
            again++
            restartedAt = SystemClock.elapsedRealtime()
        }

        fun notRestarted() {
            if (again > 0 && SystemClock.elapsedRealtime() - restartedAt < 5000) again--
        }

        fun running(on: Boolean) {
            val now = SystemClock.elapsedRealtime()
            since?.let { total += now - it }
            since = if (on) now else null
        }

        fun finish(): Long {
            running(false)
            return total
        }
    }

    private fun songStarted(came: Came = Came.Next) {
        val song = queueState.value.current?.song ?: return
        savePosition()
        if (song.live) return
        listen = Listen(song, came).also { if (deck?.isPlaying == true) it.running(true) }
        if (!graph.watch && (playState.value || deck?.playWhenReady == true)) {
            val client = account?.let(graph.accounts::client) ?: return
            scope.launch {
                try {
                    client.scrobble(song, System.currentTimeMillis(), submission = false)
                } catch (_: IOException) {
                    // "Now playing" only matters while it is true.
                }
            }
        }
    }

    private fun endListen(left: Left = Left.Changed) {
        val listen = listen ?: return
        this.listen = null
        val ms = listen.finish()
        val account = account ?: return
        // A song taken off at once says something too, unless it was only passed over on the way to another.
        if (ms < if (left == Left.Skipped) 1000 else 5000) return
        val complete = ms >= minOf(listen.song.duration * 500L, 240_000L).coerceAtLeast(5000)
        // The server hears of an episode, but the history is about music.
        if (!listen.song.music) return if (complete) tell(account, listen.song, listen.startedAt) else Unit
        if (complete) heard = heard + (listen.song.id to listen.startedAt)
        graph.plays.record(account, listen.song, listen.startedAt, ms, complete, listen.came, left, listen.again)
    }

    private fun tell(account: Account, song: Song, startedAt: Long) {
        if (graph.watch) return
        scope.launch {
            try {
                graph.accounts.client(account).scrobble(song, startedAt, submission = true)
            } catch (_: IOException) {
                // Nothing in the app depends on it.
            }
        }
    }

    private fun order(songs: List<Song>): List<Int> =
        if (settings.balancedShuffle.value && !autoMix) Shuffle.balanced(songs, heard, System.currentTimeMillis()) else Shuffle.pure(songs)

    private fun savePosition() {
        val key = account?.key ?: return
        val uid = queueState.value.current?.uid ?: return
        prefs.edit {
            putLong("uid.$key", uid)
            putLong("position.$key", position)
            if (playState.value) putLong("used.$key", System.currentTimeMillis())
        }
    }

    private fun saveSoon() {
        val key = account?.key ?: return
        saveJob?.cancel()
        saveJob = scope.launch {
            delay(400)
            savePosition()
            graph.files.write(key, "queue", SavedQueue(queueState.value))
        }
    }

    /**
     * While music plays, the position is kept here every 30 s. The server hears of every new song and
     * every pause; in between, waking the phone's radio is only worth it now and then.
     */
    private fun beat() {
        beatJob?.cancel()
        beatJob = scope.launch {
            var n = 0
            while (true) {
                delay(30_000)
                savePosition()
                if (++n % 10 == 0) pushNow()
            }
        }
    }

    private fun pushSoon() {
        if (!playState.value) return
        pushJob?.cancel()
        pushJob = scope.launch {
            delay(1500)
            push()
        }
    }

    private fun pushNow() {
        pushJob?.cancel()
        pushJob = scope.launch { push() }
    }

    private suspend fun push() {
        val account = account ?: return
        if (graph.watch) return
        if (graph.network.link.value == Link.None) return
        try {
            graph.accounts.client(account).savePlayQueue(queueState.value, position)
        } catch (_: IOException) {
            // The next change tries again.
        }
    }

    // endregion
    // region Continuing from another device

    suspend fun checkRemote() {
        val account = account ?: return
        restoreJob?.join()
        if (playState.value) return
        val found = try {
            graph.accounts.client(account).playQueue()
        } catch (_: IOException) {
            return
        }
        if (found == null || !found.fromAnotherApp) return
        val changed = try {
            OffsetDateTime.parse(found.changed.orEmpty()).toInstant().toEpochMilli()
        } catch (_: DateTimeParseException) {
            return
        }
        val newer = changed > prefs.getLong("used.${account.key}", 0)
        if (!newer || playState.value || prefs.getString("dismissed.${account.key}", null) == found.changed) return
        if (!found.sameAs(queueState.value, position)) remoteState.value = found
    }

    fun dismissRemote() {
        val key = account?.key ?: return
        prefs.edit { putString("dismissed.$key", remoteState.value?.changed) }
        remoteState.value = null
    }

    fun continueRemote() {
        val found = remoteState.value ?: return
        val own = snapshot()
        dismissRemote()
        if (!own.queue.isEmpty) park(own)
        load(PlayQueue.of(found.entry, found.currentIndex, null, own.queue.repeat), found.position, play = true)
    }

    fun returnToParked() {
        val saved = parkedState.value ?: return
        park(null)
        load(saved.queue, saved.position, play = true)
    }

    fun dismissParked() = park(null)

    private fun park(saved: SavedQueue?) {
        parkedState.value = saved
        val key = account?.key ?: return
        scope.launch { if (saved != null) graph.files.write(key, "parked", saved) else graph.files.drop(key, "parked") }
    }

    // endregion

    /** Keeps the music alive once the screen is gone. */
    private fun wake() {
        val intent = Intent(context, graph.service)
        try {
            context.startService(intent)
        } catch (_: IllegalStateException) {
            // Closed for a while and asked from the watch: Android still lets it be bound.
            if (!holding) holding = context.bindService(intent, hold, Context.BIND_AUTO_CREATE)
        }
    }

    private var holding = false
    private val hold = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) = Unit
        override fun onServiceDisconnected(name: ComponentName) = Unit
    }

    /**
     * Android only lets an app that nobody has open go on playing if a media button started it. An order from
     * the watch is not one, so the button is pressed here, once this is the player being heard.
     */
    fun holdOn() {
        if (holdJob?.isActive == true) return
        holdJob = scope.launch {
            if (withTimeoutOrNull(60_000) { while (deck?.isPlaying != true) delay(200) } == null) return@launch
            delay(300)
            val audio = context.getSystemService(AudioManager::class.java)
            for (action in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) audio.dispatchMediaKeyEvent(KeyEvent(action, KeyEvent.KEYCODE_MEDIA_PLAY))
            delay(500)
            onChange()
            delay(3000)
            if (holding) context.unbindService(hold)
            holding = false
        }
    }

    /** The app was closed for good while paused: let go of the audio hardware. */
    fun rest() {
        if (playState.value) return
        endListen()
        savePosition()
        nextDeck?.release()
        nextDeck = null
    }

    private companion object {
        const val DAY = 24 * 3600 * 1000L
        const val NEAR_END = 25_000L
        const val JOIN = "join"
        const val LOOK_AHEAD = 10
        const val PLAIN_FADE = 8
    }
}
