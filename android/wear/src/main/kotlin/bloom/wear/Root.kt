package bloom.wear

import android.text.format.DateFormat
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.wear.compose.foundation.BasicSwipeToDismissBox
import androidx.wear.compose.foundation.SwipeToDismissBoxState
import androidx.wear.compose.foundation.SwipeToDismissKeys
import androidx.wear.compose.foundation.rememberSwipeToDismissBoxState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.graphicsLayer
import androidx.wear.compose.foundation.lazy.TransformingLazyColumnState
import bloom.SongPage
import bloom.Upcoming
import bloom.Shelf
import java.util.Date
import kotlinx.coroutines.delay

sealed interface Route {
    data object Home : Route
    data object Player : Route
    data object Queue : Route
    data object Volume : Route
    data object Output : Route
    data object ForYou : Route
    data object Playlists : Route
    data object Ready : Route
    data class Songs(val shelf: Shelf) : Route
}

/** A screen that is open, with what it must not forget while another one covers it. */
class Entry(val route: Route) {
    val list = TransformingLazyColumnState()
    val pager = mutableIntStateOf(0)
    val page = mutableStateOf<SongPage?>(null)
    val queue = mutableStateOf<Upcoming?>(null)
    val ready = mutableStateOf<List<SongPage>?>(null)
    var touched = false
}

class Nav {
    /** A screen giving way to another: the [other] is the one that is not on top any more. */
    class Change(val other: Entry, val forward: Boolean)

    val stack = mutableStateListOf(Entry(Route.Home))
    var change by mutableStateOf<Change?>(null)

    fun open(route: Route) {
        val old = stack.last()
        if (old.route == route) return
        stack += Entry(route)
        change = Change(old, true)
    }

    /** [moved] if a finger has already carried the screen away. */
    fun back(moved: Boolean = false) {
        if (stack.size < 2) return
        val old = stack.removeAt(stack.lastIndex)
        change = if (moved) null else Change(old, false)
    }

    fun openPlayer() {
        val at = stack.indexOfFirst { it.route == Route.Player }
        if (at < 0) return open(Route.Player)
        if (at == stack.lastIndex) return
        val old = stack.last()
        stack.removeRange(at + 1, stack.size)
        change = Change(old, false)
    }
}

/** Every size in the app is for a screen 224 wide, and grows or shrinks with the real one. */
private const val WIDTH = 224f

@Composable
fun Root(graph: Graph, nav: Nav, ambient: Int, onExit: () -> Unit, askForNotifications: () -> Unit) {
    val density = LocalDensity.current
    val width = LocalConfiguration.current.screenWidthDp
    val scaled = remember(density, width) { Density(density.density * width / WIDTH, density.fontScale.coerceAtMost(1.1f)) }
    CompositionLocalProvider(LocalDensity provides scaled) {
        Box(Modifier.fillMaxSize().background(Color.Black)) {
            if (ambient > 0) Dimmed(graph, ambient) else Screens(graph, nav, onExit, askForNotifications)
        }
    }
}

@Composable
private fun Screens(graph: Graph, nav: Nav, onExit: () -> Unit, askForNotifications: () -> Unit) {
    val state = rememberSwipeToDismissBoxState()
    val current = nav.stack.last()
    val before = nav.stack.getOrNull(nav.stack.lastIndex - 1)
    val change = nav.change
    // From 0 to 1. It is only read when drawing, so no screen is made again while it moves.
    val step = remember(change) { Animatable(if (change == null) 1f else 0f) }
    LaunchedEffect(change) {
        if (change == null) return@LaunchedEffect
        // The new screen is made first, so that work does not eat the beginning of the movement.
        withFrameNanos { }
        step.animateTo(1f, tween(if (change.forward) 260 else 200, easing = Smooth))
        nav.change = null
    }
    BackHandler { if (nav.stack.size > 1) nav.back() else onExit() }
    if (change?.forward == true) Box(Modifier.fillMaxSize().graphicsLayer { under(step.value) }) {
        Screen(graph, nav, change.other, state, false)
    }
    BasicSwipeToDismissBox(
        onDismissed = { if (nav.stack.size > 1) nav.back(moved = true) else onExit() },
        state = state,
        modifier = Modifier.fillMaxSize().graphicsLayer {
            if (change?.forward == true) over(step.value) else if (change != null) under(1f - step.value)
        },
        backgroundKey = before ?: SwipeToDismissKeys.Background, contentKey = current, userSwipeEnabled = change == null,
    ) { background ->
        Box(Modifier.fillMaxSize().background(Color.Black)) {
            val entry = if (background) before else current
            if (entry != null) Screen(graph, nav, entry, state, !background)
        }
    }
    if (change?.forward == false) Box(Modifier.fillMaxSize().graphicsLayer { over(1f - step.value) }.background(Color.Black)) {
        Screen(graph, nav, change.other, state, false)
    }

    val own by graph.playback.playing.collectAsState()
    LaunchedEffect(own) { if (own) askForNotifications() }

    val note by graph.stage.note.collectAsState()
    LaunchedEffect(note) {
        if (note != null) {
            delay(2500)
            graph.stage.say(null)
        }
    }
    AnimatedVisibility(note != null, enter = fadeIn(), exit = fadeOut()) {
        val shown = remember { note.orEmpty() }
        Box(Modifier.fillMaxSize().padding(bottom = 26.dp), Alignment.BottomCenter) {
            Box(Modifier.padding(horizontal = 30.dp).background(White, CircleShape).padding(horizontal = 14.dp, vertical = 8.dp)) {
                Text(note ?: shown, type(12f, true, Night), lines = 2, center = true)
            }
        }
    }
}

@Composable
private fun Screen(graph: Graph, nav: Nav, entry: Entry, swipe: SwipeToDismissBoxState, active: Boolean) = when (val route = entry.route) {
    Route.Home -> HomeScreen(graph, nav, entry, active)
    Route.Player -> PlayerScreen(graph, nav, active)
    Route.Queue -> QueueScreen(graph, entry, swipe, active)
    Route.Volume -> VolumeScreen(graph, nav, active)
    Route.Output -> OutputScreen(graph, nav)
    Route.ForYou -> ForYouScreen(graph, nav, entry, active)
    Route.Playlists -> PlaylistsScreen(graph, nav, entry, swipe, active)
    Route.Ready -> ReadyScreen(graph, nav, entry, active)
    is Route.Songs -> SongsScreen(graph, nav, entry, route.shelf, swipe, active)
}

private val Smooth = CubicBezierEasing(0.2f, 0f, 0f, 1f)

/** The screen on top comes from the right, growing. */
private fun GraphicsLayerScope.over(step: Float) {
    translationX = size.width * 0.45f * (1f - step)
    scaleX = 0.88f + 0.12f * step
    scaleY = scaleX
    alpha = (step * 1.6f).coerceAtMost(1f)
    shape = CircleShape
    clip = step < 1f
}

/** The one below moves back a little and gets darker. */
private fun GraphicsLayerScope.under(step: Float) {
    translationX = -size.width * 0.12f * step
    scaleX = 1f - 0.1f * step
    scaleY = scaleX
    alpha = 1f - 0.75f * step
}

/** The screen with the light turned down: a few letters and nothing that moves. */
@Composable
private fun Dimmed(graph: Graph, minute: Int) {
    val context = LocalContext.current
    val seen by graph.stage.seen.collectAsState()
    val time = remember(minute) { DateFormat.getTimeFormat(context).format(Date()) }
    Column(Modifier.fillMaxSize().padding(horizontal = 26.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        Text(time, type(38f, color = Color(0xFFBBBBBB)))
        seen?.now?.song?.let {
            Text(it.title, type(14f, color = Color(0xFF999999)), Modifier.padding(top = 10.dp), center = true)
            Text(it.subtitle, type(12f, color = Color(0xFF777777)), center = true)
        }
    }
}
