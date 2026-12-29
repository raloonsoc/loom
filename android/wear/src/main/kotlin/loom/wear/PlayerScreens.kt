package loom.wear

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.provider.Settings
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.MarqueeSpacing
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.clickable
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.rotary.onRotaryScrollEvent
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalViewConfiguration
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import loom.Act

/** Turning the bezel or the crown. [onTurn] gets how many notches, which on a crown can be a part of one. */
@Composable
fun Modifier.turns(active: Boolean, onTurn: (Float) -> Unit): Modifier {
    val turn by rememberUpdatedState(onTurn)
    val focus = remember { FocusRequester() }
    val context = LocalContext.current
    val notch = remember { android.view.ViewConfiguration.get(context).scaledVerticalScrollFactor.coerceAtLeast(1f) }
    LaunchedEffect(active) { if (active) focus.requestFocus() }
    return onRotaryScrollEvent {
        turn(it.verticalScrollPixels / notch)
        true
    }.focusRequester(focus).focusable()
}

/** The line round the edge. Its value is only read when drawing, so moving it costs nothing else. */
private fun Modifier.ring(color: Color, part: () -> Float) = drawBehind {
    val width = 5.dp.toPx()
    val edge = width / 2 + 2.dp.toPx()
    val area = Size(size.width - edge * 2, size.height - edge * 2)
    val stroke = Stroke(width, cap = StrokeCap.Round)
    drawArc(Color(0x26FFFFFF), 0f, 360f, false, Offset(edge, edge), area, style = stroke)
    drawArc(color, -90f, 360f * part().coerceIn(0f, 1f), false, Offset(edge, edge), area, style = stroke)
}

fun clock(ms: Long): String {
    val s = ms.coerceAtLeast(0) / 1000
    return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
}

private const val STEP = 5_000f

@Composable
fun PlayerScreen(graph: Graph, nav: Nav, active: Boolean) {
    val stage = graph.stage
    val seen by stage.seen.collectAsState()
    val place by stage.place.collectAsState()
    val linked by stage.linked.collectAsState()
    val now = seen?.now
    val song = now?.song
    if (now == null) return Message(if (linked == false) "Can't reach your phone" else "")
    if (!now.signedIn) return Message("Open Loom on your phone to sign in")
    if (song == null) return Message("Nothing playing", "Choose music") { nav.back() }

    val haptics = LocalHapticFeedback.current
    val position = remember { mutableLongStateOf(seen?.position ?: 0) }
    var target by remember(song.id) { mutableStateOf<Long?>(null) }
    var turned by remember { mutableIntStateOf(0) }
    val lifecycle = LocalLifecycleOwner.current
    // Once a second is as fine as the line can show, and nothing runs with the screen off or the music paused.
    LaunchedEffect(seen, active) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                position.longValue = seen?.position ?: 0
                if (!active || !now.playing || now.waiting) break
                delay(1000)
            }
        }
    }
    LaunchedEffect(turned) {
        val to = target ?: return@LaunchedEffect
        delay(600)
        stage.order(Act.Seek, to, song = song)
        target = null
    }
    val total = now.duration.coerceAtLeast(1)
    // Follows the time at once, and glides when it jumps.
    val line = remember { Animatable(position.longValue.toFloat() / total) }
    LaunchedEffect(song.id, total) {
        snapshotFlow { (target ?: position.longValue).toFloat() / total }.collectLatest {
            if (abs(it - line.value) * total < 1500) line.snapTo(it) else line.animateTo(it, tween(280))
        }
    }
    Box(
        Modifier.fillMaxSize().turns(active) { notches ->
            if (song.live) return@turns
            val from = target ?: seen?.position ?: 0
            target = (from + (notches * STEP).toLong()).coerceIn(0, total - 1000)
            turned++
            if (abs(notches) >= 0.5f || turned % 6 == 0) haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
        },
    ) {
        Crossfade(song.coverArt, Modifier.fillMaxSize(), tween(400), "cover") {
            Cover(it, Art.FULL, Modifier.fillMaxSize(), CircleShape, Color.Black)
        }
        Box(
            Modifier.fillMaxSize().drawWithCache {
                val shade = Brush.radialGradient(listOf(Color(0x99000000), Color(0xCC000000)))
                onDrawBehind { drawRect(shade) }
            }.ring(Green) { line.value },
        )
        AnimatedContent(
            target != null, Modifier.fillMaxSize(),
            { (fadeIn(tween(160)) + scaleIn(tween(200), 0.9f)) togetherWith fadeOut(tween(110)) }, label = "seeking",
        ) { seeking ->
            if (!seeking) Controls(graph, nav, place)
            else {
                // Stays readable while it fades away.
                var to by remember { mutableLongStateOf(0) }
                target?.let { to = it }
                Seeking(song.title, to, seen?.position ?: 0, total)
            }
        }
    }
}

@Composable
private fun Seeking(title: String, to: Long, from: Long, total: Long) = Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
    val by = to - from
    Text((if (by < 0) "−" else "+") + clock(abs(by)), type(14f, true, Green))
    Text(clock(to), type(54f, true))
    Text("of ${clock(total)}", type(14f, color = Muted))
    Text(title, type(12f, color = Soft), Modifier.padding(top = 12.dp, start = 44.dp, end = 44.dp), center = true)
}

@Composable
private fun Controls(graph: Graph, nav: Nav, place: Place) {
    val stage = graph.stage
    val seen by stage.seen.collectAsState()
    val now = seen?.now ?: return
    val song = now.song ?: return
    val context = LocalContext.current
    val device = remember(place, now.playing) { if (place == Place.Phone) "Phone" else headphones(context) ?: "Watch" }
    Box(Modifier.fillMaxSize()) {
        Row(
            Modifier.align(Alignment.TopCenter).offset(y = 13.dp).clip(CircleShape).clickable { nav.open(Route.Output) }.padding(horizontal = 14.dp, vertical = 7.dp),
            Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
        ) {
            Glyph(if (place == Place.Phone) R.drawable.ic_phone else R.drawable.ic_watch, 12.dp, Soft)
            Text(device, type(11f, color = Soft))
        }
        AnimatedContent(
            song.title to (now.problem ?: song.subtitle), Modifier.align(Alignment.TopCenter).offset(y = 40.dp).fillMaxWidth(),
            { (fadeIn(tween(220)) + slideInVertically(tween(260)) { it / 4 }) togetherWith fadeOut(tween(110)) }, Alignment.TopCenter, label = "song",
        ) { (title, artist) ->
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    title, type(19f, true),
                    Modifier.padding(horizontal = 32.dp).basicMarquee(iterations = 2, initialDelayMillis = 1500, spacing = MarqueeSpacing(30.dp)),
                )
                Text(artist, type(13f, color = Soft), Modifier.padding(horizontal = 30.dp))
            }
        }
        RoundAction(
            if (now.playing) R.drawable.ic_pause else R.drawable.ic_play, if (now.playing) "Pause" else "Play", 64.dp, 30.dp,
            Modifier.align(Alignment.TopCenter).offset(y = 90.dp), White, Night,
        ) { stage.order(if (now.playing) Act.Pause else Act.Play) }
        RoundAction(R.drawable.ic_previous, "Previous", 48.dp, 26.dp, Modifier.offset(24.dp, 98.dp), Color.Transparent) { stage.order(Act.Previous) }
        RoundAction(R.drawable.ic_next, "Next", 48.dp, 26.dp, Modifier.offset(152.dp, 98.dp), Color.Transparent) { stage.order(Act.Next) }
        if (song.music) RoundAction(
            if (now.favourite) R.drawable.ic_favourite_filled else R.drawable.ic_favourite, if (now.favourite) "Remove from favorites" else "Add to favorites",
            40.dp, 19.dp, Modifier.offset(44.dp, 160.dp), tint = if (now.favourite) Green else White,
        ) { stage.order(Act.Heart, if (now.favourite) 0 else 1, song = song) }
        RoundAction(R.drawable.ic_queue_01, "Queue", 40.dp, 19.dp, Modifier.offset(92.dp, 170.dp)) { nav.open(Route.Queue) }
        RoundAction(R.drawable.ic_volume_high, "Volume", 40.dp, 19.dp, Modifier.offset(140.dp, 160.dp)) { nav.open(Route.Volume) }
    }
}

@Composable
fun VolumeScreen(graph: Graph, nav: Nav, active: Boolean) {
    val stage = graph.stage
    val seen by stage.seen.collectAsState()
    val place by stage.place.collectAsState()
    val now = seen?.now ?: return
    val haptics = LocalHapticFeedback.current
    val shown = remember { mutableIntStateOf(now.volume) }
    var part by remember { mutableFloatStateOf(0f) }
    var turned by remember { mutableIntStateOf(0) }
    LaunchedEffect(turned) {
        if (turned > 0) {
            // One message for a whole turn, not one for each notch.
            delay(70)
            stage.order(Act.Volume, shown.intValue.toLong())
        }
        delay(3500)
        if (active) nav.back()
    }
    LaunchedEffect(now.volume) { if (turned == 0) shown.intValue = now.volume }
    val level = animateFloatAsState(shown.intValue.toFloat() / now.volumeMax, spring(stiffness = 900f), label = "volume")
    fun change(by: Int) {
        val to = (shown.intValue + by).coerceIn(0, now.volumeMax)
        if (to != shown.intValue) haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
        shown.intValue = to
        turned++
    }
    Box(
        Modifier.fillMaxSize().ring(White) { level.value }.turns(active) {
            part += it
            val whole = part.toInt()
            if (whole != 0) {
                part -= whole
                change(whole)
            }
        },
    ) {
        Glyph(R.drawable.ic_volume_high, 30.dp, modifier = Modifier.align(Alignment.TopCenter).offset(y = 42.dp))
        Text("${(shown.intValue * 100f / now.volumeMax).roundToInt()}", type(50f, true), Modifier.align(Alignment.TopCenter).offset(y = 78.dp))
        RoundAction(R.drawable.ic_minus, "Lower", 44.dp, 22.dp, Modifier.offset(22.dp, 90.dp)) { change(-1) }
        RoundAction(R.drawable.ic_plus, "Louder", 44.dp, 22.dp, Modifier.offset(158.dp, 90.dp)) { change(1) }
        Row(
            Modifier.align(Alignment.TopCenter).offset(y = 152.dp).height(38.dp).clip(CircleShape).background(Card).clickable { nav.open(Route.Output) }.padding(horizontal = 18.dp),
            Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
        ) {
            Glyph(if (place == Place.Phone) R.drawable.ic_phone else R.drawable.ic_watch, 15.dp)
            Text(if (place == Place.Phone) "Phone" else "Watch", type(13f))
        }
    }
}

@Composable
fun OutputScreen(graph: Graph, nav: Nav) {
    val place by graph.stage.place.collectAsState()
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var moving by remember { mutableStateOf<Place?>(null) }
    fun choose(to: Place) {
        if (moving != null) return
        moving = to
        graph.scope.launch {
            graph.stage.move(to)
            moving = null
            if (graph.stage.place.value == to) nav.openPlayer()
        }
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 22.dp), Arrangement.spacedBy(7.dp), Alignment.CenterHorizontally) {
        Text("Play on", Type.title, Modifier.padding(top = 30.dp, bottom = 9.dp))
        for (one in Place.entries) Chip(
            if (one == Place.Phone) "Phone" else "Watch",
            when {
                moving == one -> "Moving the music…"
                one == place -> "Playing here"
                one == Place.Phone -> null
                else -> remember { headphones(context) } ?: "Speaker"
            },
            { choose(one) }, back = if (one == place) GreenCard else Card, end = { if (one == place) Glyph(R.drawable.ic_tick_02, 18.dp) },
        ) { ChipIcon(if (one == Place.Phone) R.drawable.ic_phone else R.drawable.ic_watch, if (one == place) Green else Color(0xFF3A3A41)) }
        if (place == Place.Watch) Box(Modifier.clip(CircleShape).clickable { chooseHeadphones(context) }.padding(horizontal = 14.dp, vertical = 10.dp)) {
            Text("Headphones…", type(12f, true, Green))
        }
    }
}

/** The headphones connected to the watch itself. */
fun headphones(context: Context): String? = context.getSystemService(AudioManager::class.java).getDevices(AudioManager.GET_DEVICES_OUTPUTS)
    .firstOrNull { it.type in setOf(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, AudioDeviceInfo.TYPE_BLE_HEADSET, AudioDeviceInfo.TYPE_USB_HEADSET) }
    ?.productName?.toString()

/** The watch's own screen to connect headphones; it closes by itself when done. */
fun chooseHeadphones(context: Context) {
    val bluetooth = Intent(Settings.ACTION_BLUETOOTH_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
        .putExtra("EXTRA_CONNECTION_ONLY", true).putExtra("EXTRA_CLOSE_ON_CONNECT", true).putExtra("android.bluetooth.devicepicker.extra.FILTER_TYPE", 1)
    try {
        context.startActivity(bluetooth)
    } catch (_: ActivityNotFoundException) {
        // The message on screen says what to do.
    }
}
