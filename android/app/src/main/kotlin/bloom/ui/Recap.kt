package bloom.ui

import android.content.pm.ActivityInfo
import android.provider.Settings.Global
import android.view.WindowInsetsController
import android.view.accessibility.AccessibilityManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import bloom.Graph
import bloom.R
import bloom.core.Recap
import bloom.core.Song
import bloom.data.CoverSize
import bloom.data.coverRequest
import bloom.playback.Taster
import coil3.SingletonImageLoader
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** One screen of the summary. [ink] is the color of what is written on it. */
class RecapPage(
    val back: Color, val ink: Color,
    /** What is heard; without one, whatever was playing goes on. */
    val song: Song?,
    val seconds: Float = 8f,
    val body: @Composable (Moment) -> Unit,
)

/**
 * The seconds a page has been on screen. Everything that moves is worked out from this while drawing, so holding
 * a finger stops it all at once and nothing is composed again to move it.
 */
@Stable
class Moment(from: Float) {
    var now by mutableFloatStateOf(from)

    /** From 0 to 1 in [length] seconds, starting at [from], slower towards the end. */
    fun at(from: Float, length: Float = 0.7f): Float {
        val left = 1 - ((now - from) / length).coerceIn(0f, 1f)
        return 1 - left * left * left * left
    }

    /** Like [at], going a little too far and coming back. */
    fun jump(from: Float, length: Float = 0.6f): Float {
        val x = ((now - from) / length).coerceIn(0f, 1f) - 1
        return 1 + 2.4f * x * x * x + 1.4f * x * x
    }
}

private class Shown(val index: Int, val from: Offset, val moment: Moment)

/** The announcement in For you. */
@Composable
fun RecapCard(recap: Recap, open: () -> Unit) {
    val context = LocalContext.current
    val pictures = remember(recap) { recap.covers() }
    val fan = remember { Animatable(0f) }
    LaunchedEffect(recap) {
        // Ready before anyone opens it, and kept on the phone in case there is no signal then.
        val loader = SingletonImageLoader.get(context)
        (listOfNotNull(recap.artist.picture) + pictures).forEach { id -> coverRequest(context, id, CoverSize.Large)?.let(loader::enqueue) }
        fan.animateTo(1f, spring(0.55f, 120f))
    }
    val shape = RoundedCornerShape(24.dp)
    Box(Modifier.fillMaxWidth().height(290.dp).clip(shape).background(Pink).clickable(role = Role.Button, onClickLabel = "Open", onClick = open)) {
        Column(Modifier.padding(20.dp)) {
            Text("Your ${recap.year}\nis here", style = Type.title.copy(fontSize = 44.sp, lineHeight = 46.sp), color = Color.White)
            Text("${count(recap.minutes.toInt(), "minute")}, all in one place", Modifier.padding(top = 8.dp), style = Type.item, color = DEEP)
        }
        pictures.take(3).forEachIndexed { i, id ->
            Cover(
                id, 124.dp,
                Modifier.align(Alignment.BottomStart).graphicsLayer {
                    translationX = (20 + 86 * i * fan.value).dp.toPx()
                    translationY = (34 + 90 * (1 - fan.value)).dp.toPx()
                    rotationZ = (-7f + 9 * i) * fan.value
                },
                RoundedCornerShape(12.dp), large = true,
            )
        }
        Box(Modifier.align(Alignment.BottomEnd).padding(18.dp).size(54.dp).background(DEEP, CircleShape), contentAlignment = Alignment.Center) {
            Glyph(R.drawable.ic_play, size = 24.dp, tint = Color.White)
        }
    }
}

/** One of each album, the most played first. */
fun Recap.covers() = (songs.map { it.song } + listOfNotNull(craze?.song) + months.filterNotNull() + playlist.take(20))
    .filter { it.coverArt != null }.distinctBy { it.albumId ?: it.coverArt }.mapNotNull { it.coverArt }.distinct().take(24)

/** What covers everything while the summary is open. */
@Composable
fun BoxScope.RecapLayer(graph: Graph) {
    val actions = LocalActions.current
    val nav = actions.nav
    if (!nav.recap) return
    // It must not change halfway through.
    var recap by remember { mutableStateOf(graph.recaps.current.value) }
    LaunchedEffect(Unit) {
        if (recap != null) return@LaunchedEffect
        graph.recaps.open()
        recap = graph.recaps.current.value
        if (recap == null) nav.recap = false
    }
    recap?.let { RecapStory(graph, it) { nav.recap = false } }
    Messages(actions, Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 52.dp))
}

@Composable
private fun RecapStory(graph: Graph, recap: Recap, close: () -> Unit) {
    val context = LocalContext.current
    val activity = LocalActivity.current
    val view = LocalView.current
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val scope = rememberCoroutineScope()
    // With animations off, or with someone reading the screen aloud, pages are complete from the start and wait.
    val still = remember {
        Global.getFloat(context.contentResolver, Global.ANIMATOR_DURATION_SCALE, 1f) == 0f ||
            context.getSystemService(AccessibilityManager::class.java).isTouchExplorationEnabled
    }
    val pages = remember(recap) { recapPages(graph, recap) }
    val taster = remember { Taster(graph) }
    var shown by remember { mutableStateOf(Shown(0, Offset(0.5f, 0.3f), Moment(if (still) DONE else 0f))) }
    var below by remember { mutableStateOf<Shown?>(null) }
    // Put together out of sight while the one before is quiet, so that turning the page is smooth.
    var ahead by remember { mutableStateOf<Shown?>(null) }
    var held by remember { mutableStateOf(false) }
    val drag = remember { Animatable(0f) }

    fun go(to: Int) {
        if (to !in pages.indices || to == shown.index) return
        below = shown.takeUnless { still }
        shown = ahead?.takeIf { it.index == to } ?: Shown(to, Offset(if (to > shown.index) 1f else 0f, 0.75f), Moment(if (still) DONE else 0f))
        ahead = null
    }
    fun leave() {
        scope.launch {
            drag.animateTo(view.height.toFloat(), tween(260))
            close()
        }
    }

    DisposableEffect(Unit) {
        val before = activity?.requestedOrientation
        activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        view.keepScreenOn = true
        graph.recaps.seen(recap.year)
        onDispose {
            if (before != null) activity.requestedOrientation = before
            view.keepScreenOn = false
            taster.close()
        }
    }
    val page = pages[shown.index]
    val dark = palette.dark
    val pale = page.ink != Color.White
    fun icons(black: Boolean) {
        val bars = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
        activity?.window?.insetsController?.setSystemBarsAppearance(if (black) bars else 0, bars)
    }
    LaunchedEffect(pale) {
        // When the app has just opened, it sets its own first.
        repeat(2) { withFrameNanos { } }
        icons(pale)
    }
    DisposableEffect(dark) { onDispose { icons(!dark) } }
    LaunchedEffect(shown) { page.song?.takeUnless { it.gone }?.let(taster::play) }
    LaunchedEffect(Unit) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            taster.resume()
            try {
                awaitCancellation()
            } finally {
                taster.pause()
            }
        }
    }
    LaunchedEffect(shown, still) {
        if (still) return@LaunchedEffect
        val moment = shown.moment
        val last = shown.index == pages.lastIndex
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            var before = 0L
            while (true) {
                if (held) {
                    snapshotFlow { held }.first { !it }
                    before = 0
                }
                withFrameNanos { frame ->
                    // A slow frame delays the show instead of skipping part of it.
                    if (before != 0L) moment.now += ((frame - before) / 1e9f).coerceAtMost(0.05f)
                    before = frame
                }
                if (below != null && moment.now > REVEAL) below = null
                if (!last && ahead == null && moment.now > QUIET) ahead = Shown(shown.index + 1, Offset(1f, 0.75f), Moment(0f))
                if (moment.now < page.seconds) continue
                if (last) break
                go(shown.index + 1)
                break
            }
        }
    }
    BackHandler { leave() }

    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale.coerceAtMost(1.1f))) {
        Box(
            Modifier.fillMaxSize().offset { IntOffset(0, drag.value.roundToInt()) }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        held = true
                        var pulled = 0f
                        var moved = false
                        var up = down.uptimeMillis
                        var done = false
                        while (true) {
                            val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                            up = change.uptimeMillis
                            if (!change.pressed) {
                                done = !change.isConsumed
                                break
                            }
                            pulled += change.positionChange().y
                            if (abs(pulled) > viewConfiguration.touchSlop || abs(change.position.x - down.position.x) > viewConfiguration.touchSlop) moved = true
                            if (moved) {
                                change.consume()
                                val to = pulled.coerceAtLeast(0f)
                                scope.launch { drag.snapTo(to) }
                            }
                        }
                        held = false
                        when {
                            moved && pulled > 110.dp.toPx() -> leave()
                            moved -> scope.launch { drag.animateTo(0f, spring()) }
                            done && up - down.uptimeMillis < 350 -> go(shown.index + if (down.position.x < size.width * 0.3f) -1 else 1)
                        }
                    }
                }
                .semantics {
                    customActions = listOf(
                        CustomAccessibilityAction("Next") { go(shown.index + 1); true },
                        CustomAccessibilityAction("Previous") { go(shown.index - 1); true },
                    )
                },
        ) {
            listOfNotNull(below, shown, ahead).forEach { one ->
                key(one) { PageBox(pages[one.index], one, Modifier.offset { IntOffset(if (one === ahead) 20_000 else 0, 0) }) }
            }
            Column(Modifier.statusBarsPadding().padding(top = 10.dp).padding(horizontal = 22.dp)) {
                val now = shown
                Canvas(Modifier.fillMaxWidth().height(3.dp)) {
                    val gap = 4.dp.toPx()
                    val w = (size.width - gap * (pages.size - 1)) / pages.size
                    val round = CornerRadius(size.height / 2)
                    pages.indices.forEach { i ->
                        val part = if (i < now.index) 1f else if (i > now.index) 0f else (now.moment.now / page.seconds).coerceIn(0f, 1f)
                        val at = Offset(i * (w + gap), 0f)
                        drawRoundRect(page.ink.copy(alpha = 0.3f), at, Size(w, size.height), round)
                        if (part > 0) drawRoundRect(page.ink, at, Size(w * part, size.height), round)
                    }
                }
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                    Text("Your ${recap.year}", style = Type.button, color = page.ink)
                    IconAction(R.drawable.ic_add_01, "Close", Modifier.offset(x = 13.dp).rotated45(), tint = page.ink) { leave() }
                }
            }
        }
    }
}

/** A page appears as a circle that grows over the one before. */
@Composable
private fun PageBox(page: RecapPage, one: Shown, modifier: Modifier) {
    val path = remember { Path() }
    val moment = one.moment
    Box(
        modifier.fillMaxSize().drawWithContent {
            val part = moment.at(0f, REVEAL)
            if (part >= 1f) return@drawWithContent drawContent()
            val center = Offset(size.width * one.from.x, size.height * one.from.y)
            path.rewind()
            path.addOval(androidx.compose.ui.geometry.Rect(center, hypot(size.width, size.height) * part))
            clipPath(path) { this@drawWithContent.drawContent() }
        }.background(page.back),
        contentAlignment = Alignment.TopCenter,
    ) {
        page.body(moment)
    }
}

/** The part of a page below the bars, no wider than a phone. */
@Composable
fun RecapColumn(content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit) = Column(
    Modifier.widthIn(max = 520.dp).fillMaxHeight().fillMaxWidth().statusBarsPadding().navigationBarsPadding().padding(start = 22.dp, end = 22.dp, top = 62.dp, bottom = 22.dp),
    content = content,
)

const val DONE = 100f
private const val REVEAL = 0.6f
/** When everything on a page has already come in. */
private const val QUIET = 3.2f
val DEEP = Color(0xFF2B0319)
