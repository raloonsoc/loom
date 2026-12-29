package bloom.wear

import android.os.SystemClock
import androidx.wear.tiles.TileService
import bloom.Act
import bloom.Now
import bloom.Order
import bloom.Handed
import bloom.Upcoming
import bloom.Wire
import bloom.core.Repeat
import bloom.core.Song
import bloom.playback.Desk
import java.io.IOException
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.launch

enum class Place { Phone, Watch }

/** The last thing known about the player, and when it was true, so the time can be counted here. */
class Seen(val now: Now, private val at: Long = SystemClock.elapsedRealtime()) {
    val position: Long
        get() {
            val run = if (now.playing && !now.waiting) SystemClock.elapsedRealtime() - at else 0
            return (now.position + run).coerceIn(0, now.duration.coerceAtLeast(0))
        }
}

/** The player on screen, be it the phone's or the watch's own. */
class Stage(private val graph: Graph) {
    private val scope get() = graph.scope
    private val desk = Desk(graph, graph.lists::whole)
    private val placeState = MutableStateFlow(Place.Phone)
    private val seenState = MutableStateFlow<Seen?>(null)
    private val linkState = MutableStateFlow<Boolean?>(null)
    private val notes = MutableStateFlow<String?>(null)
    private var watching: Job? = null
    private var own: Job? = null
    /** The watch took over only because the phone was not there. */
    private var alone = false
    private var sent = 0
    private var answered = 0

    val place: StateFlow<Place> get() = placeState
    val seen: StateFlow<Seen?> get() = seenState
    /** Whether the phone answers. Null while finding out. */
    val linked: StateFlow<Boolean?> get() = linkState
    /** Something to tell for a moment. */
    val note: StateFlow<String?> get() = notes

    fun say(text: String?) {
        notes.value = text
    }

    /** Only while Bloom is on screen. */
    fun open() {
        if (watching != null) return
        graph.phone.listen(true)
        if (graph.playback.playing.value) go(Place.Watch)
        watching = scope.launch {
            launch { graph.phone.told.collect { if (placeState.value == Place.Phone && sent == answered) show(it) } }
            launch { graph.phone.near.collect { if (it == true && linkState.value == false) refresh() } }
            refresh()
            launch { graph.lists.openHome() }
            graph.lists.sync()
            while (true) {
                delay(8 * 60_000)
                if (placeState.value == Place.Phone) refresh()
            }
        }
        if (placeState.value == Place.Watch) follow()
    }

    fun close() {
        watching?.cancel()
        watching = null
        own?.cancel()
        own = null
        graph.phone.listen(false)
    }

    private suspend fun refresh() {
        try {
            val now = Wire.unpack<Now>(graph.phone.ask(Wire.NOW))
            linkState.value = true
            if (alone && !graph.playback.playing.value) go(Place.Phone)
            if (placeState.value == Place.Phone) show(now)
        } catch (_: IOException) {
            linkState.value = false
            // With no phone to control, the watch is the only player there is.
            if (placeState.value == Place.Phone) {
                go(Place.Watch)
                alone = true
            }
        }
    }

    private fun show(now: Now) {
        val prev = seenState.value?.now
        seenState.value = Seen(now)
        if (prev?.song?.id != now.song?.id || prev?.playing != now.playing) {
            TileService.getUpdater(graph.app).requestUpdate(BloomTile::class.java)
        }
    }

    private fun go(to: Place) {
        placeState.value = to
        alone = false
        own?.cancel()
        own = null
        if (to == Place.Watch) follow()
    }

    private fun follow() {
        if (own?.isActive == true) return
        graph.playback.restoreNow()
        own = scope.launch { desk.changes.onStart { emit(null) }.collect { show(desk.now()) } }
    }

    /** Shows the result at once and corrects it with the answer. */
    fun order(act: Act, value: Long = 0, page: String? = null, index: Int = 0, song: Song? = null) {
        val order = Order(act, value, page, index, song)
        seenState.value?.let { seen -> guess(seen, order)?.let(::show) }
        scope.launch { send(order) }
    }

    private suspend fun send(order: Order) {
        if (placeState.value == Place.Watch) {
            try {
                val song = order.song
                if (order.act == Act.Heart && song != null && linkState.value == true) {
                    graph.phone.ask(Wire.DO, Wire.pack(order))
                    graph.library.starChanged(song.id, order.value == 1L)
                } else desk.obey(order)
            } catch (error: IOException) {
                say(error.message?.takeIf { it.length < 60 } ?: "No connection")
            }
            return show(desk.now())
        }
        val turn = ++sent
        try {
            val now = Wire.unpack<Now>(graph.phone.ask(Wire.DO, Wire.pack(order)))
            linkState.value = true
            // An older answer would undo for a moment what was tapped since.
            if (turn == sent && placeState.value == Place.Phone) show(now)
            now.problem?.let(::say)
        } catch (_: IOException) {
            say("Can't reach your phone")
            linkState.value = false
        } finally {
            if (turn == sent) answered = turn
        }
    }

    private fun guess(seen: Seen, order: Order): Now? {
        val now = seen.now.copy(position = seen.position)
        return when (order.act) {
            Act.Play -> now.copy(playing = true)
            Act.Pause -> now.copy(playing = false)
            Act.Seek -> now.copy(position = order.value)
            Act.Heart -> if (order.song?.id == now.song?.id) now.copy(favourite = order.value == 1L) else null
            Act.Volume -> now.copy(volume = order.value.toInt())
            Act.Shuffle -> now.copy(shuffled = !now.shuffled)
            Act.Repeat -> now.copy(repeat = Repeat.entries[(now.repeat.ordinal + 1) % Repeat.entries.size])
            Act.Open -> order.song?.let { now.copy(song = it, playing = true, waiting = true, position = 0, duration = it.duration * 1000L, favourite = false) }
            else -> null
        }
    }

    suspend fun queue(): Upcoming = if (placeState.value == Place.Watch) desk.upcoming() else Wire.unpack(graph.phone.ask(Wire.QUEUE))

    /** Takes the music to the other device, at the same second. Only ever because someone asked. */
    suspend fun move(to: Place) {
        if (to == placeState.value) return
        try {
            if (to == Place.Watch) {
                graph.lists.sync()
                val handed = if (linkState.value == false) null else Wire.unpack<Handed>(graph.phone.ask(Wire.TAKE))
                go(Place.Watch)
                if (handed != null && !handed.saved.queue.isEmpty) graph.playback.take(handed.saved, handed.playing)
            } else {
                val saved = graph.playback.snapshot()
                val playing = graph.playback.playing.value
                val body = if (saved.queue.isEmpty) null else Wire.packQueue(saved, playing)
                val now = Wire.unpack<Now>(if (body != null) graph.phone.ask(Wire.GIVE, body) else graph.phone.ask(Wire.NOW))
                graph.playback.pause()
                linkState.value = true
                go(Place.Phone)
                show(now)
            }
        } catch (_: IOException) {
            say("Can't reach your phone")
        }
    }
}
