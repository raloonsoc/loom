package loom.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableFloatState
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.ResolvedTextDirection
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import java.io.IOException
import kotlin.math.PI
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.Ground
import loom.core.LyricLine
import loom.core.Lyrics
import loom.core.Repeat
import loom.core.SmoothClock
import loom.core.Song
import loom.core.SubsonicClient.StarKind
import loom.core.Sweep
import loom.core.modeAccentOf
import loom.core.panelOf
import loom.playback.Playback
import loom.playback.Status

/** The position, read only while something on screen needs it. */
@Composable
private fun position(playback: Playback, everyMs: Long): State<Long> {
    val playing by playback.playing.collectAsState()
    val queue by playback.queue.collectAsState()
    val status by playback.status.collectAsState()
    val owner = LocalLifecycleOwner.current
    val inView = LocalInView.current
    return produceState(playback.position, playing, queue.current?.uid, status, inView) {
        owner.repeatOnLifecycle(Lifecycle.State.STARTED) {
            value = playback.position
            while (playing && inView) {
                beat(everyMs)
                value = playback.position
            }
        }
    }
}

@Composable
private fun statusText(status: Status): String? = when (status) {
    Status.Reconnecting -> "Reconnecting…"
    Status.Offline -> "Waiting for the connection"
    else -> null
}

@Composable
fun MiniPlayer(graph: Graph, onOpen: () -> Unit) {
    val playback = graph.playback
    val queue by playback.queue.collectAsState()
    val playing by playback.playing.collectAsState()
    val status by playback.status.collectAsState()
    val song = queue.current?.song ?: return
    val p = palette
    val shape = RoundedCornerShape(20.dp)
    Row(
        Modifier.fadeBehind().besideButtons().padding(start = 12.dp, end = 12.dp, bottom = 8.dp).fillMaxWidth().shadow(if (p.dark) 0.dp else 6.dp, shape).clip(shape)
            .background(p.raised).border(1.dp, p.border, shape).clickable(onClickLabel = "Open player", onClick = onOpen)
            .pointerInput(Unit) { detectVerticalDragGestures { _, amount -> if (amount < -12) onOpen() } }
            .heightIn(min = 62.dp).padding(start = 9.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Cover(song.coverArt, 44.dp, shape = RoundedCornerShape(13.dp), icon = song.icon)
        Column(Modifier.weight(1f).padding(start = 11.dp, end = 8.dp, top = 8.dp, bottom = 8.dp)) {
            SlidingLine(song.title, playing, Type.item.copy(fontWeight = FontWeight.SemiBold))
            Line(statusText(status) ?: song.subtitle, Type.small, if (statusText(status) != null) p.accent else p.muted)
        }
        MixMark(playback, named = false)
        RingPlay(playback, playing, status, song.live)
        IconAction(R.drawable.ic_next, "Next", size = 20.dp, still = true) { playback.next() }
    }
}

/** Play with the position of the song around it. A radio station has none. */
@Composable
private fun RingPlay(playback: Playback, playing: Boolean, status: Status, live: Boolean) {
    val p = palette
    val slow = slow(playing, status)
    val at = position(playback, 1000)
    Box(Modifier.size(48.dp).clip(CircleShape).clickable(role = Role.Button) { playback.toggle() }, contentAlignment = Alignment.Center) {
        if (slow) Spinner(size = RING, color = p.text)
        else if (!live) Canvas(Modifier.size(RING)) {
            val total = playback.duration
            val width = 2.dp.toPx()
            val box = Size(size.width - width, size.height - width)
            val corner = Offset(width / 2, width / 2)
            drawArc(p.text.copy(alpha = 0.24f), 0f, 360f, false, corner, box, style = Stroke(width))
            val part = if (total > 0) (at.value.toFloat() / total).coerceIn(0f, 1f) else 0f
            if (part > 0) drawArc(p.text, -90f, 360 * part, false, corner, box, style = Stroke(width, cap = StrokeCap.Round))
        }
        Box(Modifier.size(34.dp).background(p.text, CircleShape), contentAlignment = Alignment.Center) {
            Glyph(if (playing) R.drawable.ic_pause else R.drawable.ic_play, size = 16.dp, tint = p.page, label = if (playing) "Pause" else "Play")
        }
    }
}

private val RING = 41.dp

/** Most songs start at once: a spinner for a blink would only flicker. */
@Composable
private fun slow(playing: Boolean, status: Status): Boolean {
    val waiting = playing && status != Status.Ready
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(waiting) {
        slow = false
        if (waiting) {
            delay(400)
            slow = true
        }
    }
    return slow
}

@Composable
private fun PlayButton(playback: Playback, playing: Boolean, status: Status, icon: Int, modifier: Modifier = Modifier, tint: Color = palette.text) {
    val slow = slow(playing, status)
    Box(modifier.size(48.dp).clip(CircleShape).clickable(role = Role.Button) { playback.toggle() }, contentAlignment = Alignment.Center) {
        if (slow) Spinner(size = icon.dp, color = tint)
        Glyph(if (playing) R.drawable.ic_pause else R.drawable.ic_play, size = if (slow) (icon / 2).dp else icon.dp, tint = tint, label = if (playing) "Pause" else "Play")
    }
}

@Composable
fun PlayerScreen(graph: Graph, page: PlayerPage, drag: MutableFloatState, onPage: (PlayerPage) -> Unit, onClose: () -> Unit) {
    val playback = graph.playback
    val queue by playback.queue.collectAsState()
    val playing by playback.playing.collectAsState()
    val song = queue.current?.song ?: return LaunchedEffect(Unit) { onClose() }
    val scope = rememberCoroutineScope()
    var down by drag
    var settling by remember { mutableStateOf<Job?>(null) }
    BackHandler { if (page == PlayerPage.Cover) onClose() else onPage(PlayerPage.Cover) }
    Box(
        Modifier.fillMaxSize().graphicsLayer { translationY = down }
            .draggable(
                rememberDraggableState { down = (down + it).coerceAtLeast(0f) }, Orientation.Vertical,
                onDragStarted = { settling?.cancel() },
                onDragStopped = { speed ->
                    if (down > 300 || speed > 1800) onClose()
                    else settling = scope.launch { animate(down, 0f) { value, _ -> down = value } }
                },
            )
            // Touches must not reach the screen underneath.
            .clickable(remember { MutableInteractionSource() }, null) { },
    ) {
        Backdrop(song.coverArt, playing)
        val panel = rememberPanel(song.coverArt)
        Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
            val wide = LocalConfiguration.current.let { it.screenWidthDp > it.screenHeightDp }
            AnimatedContent(page == PlayerPage.Cover, Modifier.fillMaxSize(), { fadeIn(tween(200)) togetherWith fadeOut(tween(140)) }, label = "page") { cover ->
                if (cover) CoverPage(graph, song, queue.source, playing, wide, panel, onPage, onClose)
                else WordsOrQueue(graph, song, page, playing, panel, onPage, onClose)
            }
        }
    }
}

@Composable
private fun CoverPage(graph: Graph, song: Song, source: String?, playing: Boolean, wide: Boolean, panel: PanelColors, onPage: (PlayerPage) -> Unit, onClose: () -> Unit) {
    val nav = LocalActions.current.nav
    val scale by animateFloatAsState(if (playing) 1f else 0.94f, tween(350), label = "cover")
    val art = @Composable { modifier: Modifier ->
        Box(modifier.padding(horizontal = 24.dp), contentAlignment = Alignment.Center) {
            CoverBox(
                song.coverArt,
                Modifier.aspectRatio(1f).graphicsLayer {
                    scaleX = scale
                    scaleY = scale
                }.shadow(20.dp, RoundedCornerShape(34.dp)),
                RoundedCornerShape(34.dp), song.icon, large = true, iconSize = 96.dp,
            )
        }
    }
    val rest = @Composable { gap: Dp ->
        SongTitle(graph, song, panel)
        Seek(graph.playback, song.live, withQuality = true)
        Controls(graph, playing)
        Spacer(Modifier.height(gap))
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (song.music) Pill("Lyrics", R.drawable.ic_mic_01, Modifier.weight(1f)) { onPage(PlayerPage.Lyrics) }
            Pill("Up next", R.drawable.ic_queue_01, Modifier.weight(1f)) { onPage(PlayerPage.Queue) }
        }
    }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            PanelAction(R.drawable.ic_arrow_down_01, "Close player", panel, size = 24.dp, onClick = onClose)
            Column(Modifier.weight(1f), horizontalAlignment = Alignment.CenterHorizontally) {
                if (source != null) {
                    Text("Playing from", style = Type.small, color = soft())
                    Line(source, Type.item.copy(fontWeight = FontWeight.SemiBold))
                }
            }
            if (song.live) Spacer(Modifier.size(48.dp)) else PanelAction(R.drawable.ic_more_horizontal, "More options", panel) { nav.sheet = Sheet.OfSong(song) }
        }
        if (wide) Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
            art(Modifier.weight(0.8f))
            Column(Modifier.weight(1f)) { rest(0.dp) }
        } else BoxWithConstraints(Modifier.fillMaxSize()) {
            // Tall screens leave room to spare: part of it lifts the controls to where the thumb is.
            val spare = maxHeight - (maxWidth - 48.dp) - COVER_PAGE_CONTROLS
            Column(Modifier.fillMaxSize()) {
                art(Modifier.weight(1f).fillMaxWidth())
                rest((spare * 0.4f).coerceIn(0.dp, 90.dp))
            }
        }
    }
}

/** Roughly what the title, the position and the buttons take under the cover. */
private val COVER_PAGE_CONTROLS = 300.dp

/** Muted text over the coloured background: a see-through white or black reads better than grey. */
@Composable
internal fun soft() = palette.text.copy(alpha = 0.76f)

@Composable
private fun SongTitle(graph: Graph, song: Song, panel: PanelColors) {
    val actions = LocalActions.current
    val stars by graph.library.starredIds.collectAsState()
    val status by graph.playback.status.collectAsState()
    val playing by graph.playback.playing.collectAsState()
    Row(Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            SlidingLine(song.title, playing, Type.song)
            val problem = statusText(status)
            if (problem != null) Line(problem, Type.artist, palette.text)
            else SlidingLine(listOfNotNull(song.subtitle.takeIf { it.isNotBlank() }, song.album?.takeIf { it.isNotBlank() }).distinct().joinToString(" · "), playing, Type.artist, soft())
        }
        if (song.music) PanelHeart(song.id in stars, panel, 48.dp) { actions.star(song.id, StarKind.Song) }
    }
}

class PanelColors(private val back: State<Color>, private val front: State<Color>) {
    val color get() = back.value
    val chosen get() = front.value
}

/** Takes the tone of the cover as slowly as the background does. */
@Composable
fun rememberPanel(cover: String?, ground: Ground = if (palette.dark) Ground.Dark else Ground.Light): PanelColors {
    val colors = rememberCoverColors(cover)
    val panel = remember(colors, ground) { panelOf(colors.orEmpty(), ground) }
    val back = animateColorAsState(Color(panel.color), tween(FADE), label = "panel")
    val front = animateColorAsState(Color(panel.chosen), tween(FADE), label = "chosen")
    return remember(back, front) { PanelColors(back, front) }
}

@Composable
private fun PanelAction(icon: Int, label: String, panel: PanelColors, side: Dp = 44.dp, size: Dp = 22.dp, tint: Color = palette.text, onClick: () -> Unit) =
    RoundAction(icon, label, side = side, size = size, tint = tint, back = panel.color, onClick = onClick)

@Composable
private fun PanelHeart(on: Boolean, panel: PanelColors, side: Dp = 44.dp, onClick: () -> Unit) = PanelAction(
    if (on) R.drawable.ic_favourite_filled else R.drawable.ic_favourite, if (on) "Remove from favorites" else "Add to favorites",
    panel, side, tint = if (on) palette.heart else palette.text, onClick = onClick,
)

@Composable
private fun Pill(text: String, icon: Int, modifier: Modifier, onClick: () -> Unit) = Row(
    modifier.height(48.dp).clip(RoundedCornerShape(12.dp)).background(palette.veil).clickable(role = Role.Button, onClick = onClick),
    horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
) {
    Glyph(icon, size = 18.dp)
    Text(text, style = Type.button)
}

@Composable
private fun Seek(playback: Playback, live: Boolean, withQuality: Boolean = false) {
    // As tall as the line it takes the place of, so the buttons do not move.
    if (live) return Box(Modifier.fillMaxWidth().height(if (withQuality) 56.dp else 52.dp))
    val at by position(playback, 200)
    val total = playback.duration
    var dragged by remember { mutableStateOf<Float?>(null) }
    // Until the player catches up with a jump, show where the finger left it.
    var held by remember { mutableStateOf<Float?>(null) }
    LaunchedEffect(held) {
        delay(400)
        held = null
    }
    val part = dragged ?: held ?: if (total > 0) (at.toFloat() / total).coerceIn(0f, 1f) else 0f
    val shownMs = (part * total).toLong()
    val p = palette
    val height by animateFloatAsState(if (dragged != null) 8f else 4f, label = "bar")
    val end by rememberUpdatedState { to: Float ->
        held = to
        dragged = null
        playback.seekTo((to * playback.duration).toLong())
    }
    Column(Modifier.padding(horizontal = 24.dp)) {
        Canvas(
            Modifier.fillMaxWidth().height(32.dp)
                .semantics {
                    contentDescription = "Position"
                    progressBarRangeInfo = ProgressBarRangeInfo(part, 0f..1f)
                    setProgress { end(it); true }
                }
                .pointerInput(Unit) { detectTapGestures { end((it.x / size.width).coerceIn(0f, 1f)) } }
                .pointerInput(Unit) {
                    detectHorizontalDragGestures(
                        onDragStart = { dragged = (it.x / size.width).coerceIn(0f, 1f) },
                        onDragEnd = { dragged?.let(end) }, onDragCancel = { dragged = null },
                    ) { change, _ ->
                        change.consume()
                        dragged = (change.position.x / size.width).coerceIn(0f, 1f)
                    }
                },
        ) {
            val h = height.dp.toPx()
            val top = Offset(0f, (size.height - h) / 2)
            val round = CornerRadius(h / 2)
            drawRoundRect(p.track, top, Size(size.width, h), round)
            drawRoundRect(p.text, top, Size(size.width * part, h), round)
        }
        Box(Modifier.heightIn(min = if (withQuality) 24.dp else 0.dp), contentAlignment = Alignment.Center) {
            Row {
                Text(clock(shownMs / 1000), Modifier.weight(1f), style = Type.digits.copy(fontSize = Type.label.fontSize), color = soft())
                Text("-" + clock(((total - shownMs) / 1000).coerceAtLeast(0)), style = Type.digits.copy(fontSize = Type.label.fontSize), color = soft())
            }
            if (withQuality) Quality(playback, if (total >= HOUR) LONG_TIME else TIME)
            MixMark(playback)
        }
    }
}

/** Between the two times, which take [side] times the size of their letters. AutoMix needs the same place while it joins two songs. */
@Composable
private fun Quality(playback: Playback, side: Float) {
    val quality by playback.quality.collectAsState()
    val mixing by playback.mixing.collectAsState()
    AnimatedContent(
        quality.takeUnless { mixing }, Modifier.padding(horizontal = with(LocalDensity.current) { Type.label.fontSize.toDp() } * side),
        { fadeIn(tween(200)) togetherWith fadeOut(tween(140)) }, contentAlignment = Alignment.Center, label = "quality",
    ) { text ->
        if (text != null) Box(Modifier.background(palette.veil, RoundedCornerShape(9.dp)).padding(horizontal = 10.dp, vertical = 3.dp)) {
            // Large text shrinks before it is cut.
            BasicText(
                text, style = Type.label.copy(color = soft(), lineHeight = TextUnit.Unspecified), maxLines = 1, overflow = TextOverflow.Ellipsis,
                autoSize = TextAutoSize.StepBased(7.sp, Type.label.fontSize, 0.25.sp),
            )
        }
    }
}

private const val HOUR = 3_600_000
private const val TIME = 3.2f
private const val LONG_TIME = 4.7f

@Composable
private fun Controls(graph: Graph, playing: Boolean, small: Boolean = false) {
    val playback = graph.playback
    val queue by playback.queue.collectAsState()
    val status by playback.status.collectAsState()
    val lit by rememberModeAccent(queue.current?.song?.coverArt)
    Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = if (small) 4.dp else 10.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Mode(R.drawable.ic_shuffle, if (queue.shuffled) "Turn shuffle off" else "Turn shuffle on", queue.shuffled, lit, onClick = playback::toggleShuffle)
        IconAction(R.drawable.ic_previous, "Previous", size = 28.dp, still = true, onClick = playback::previous)
        PlayButton(playback, playing, status, 26, Modifier.size(if (small) 56.dp else 68.dp).background(palette.text, CircleShape), palette.page)
        IconAction(R.drawable.ic_next, "Next", size = 28.dp, still = true, onClick = playback::next)
        val repeat = when (queue.repeat) {
            Repeat.Off -> "Repeat is off"
            Repeat.All -> "Repeating all"
            Repeat.One -> "Repeating this song"
        }
        Mode(R.drawable.ic_repeat, repeat, queue.repeat != Repeat.Off, lit, if (queue.repeat == Repeat.One) "1" else null, playback::cycleRepeat)
    }
}

/** As slow as the background, over which it can always be seen. */
@Composable
private fun rememberModeAccent(cover: String?): State<Color> {
    val colors = rememberCoverColors(cover)
    val ground = if (palette.dark) Ground.Dark else Ground.Light
    val accent = remember(colors, ground) { Color(modeAccentOf(colors.orEmpty(), ground)) }
    return key(ground) { animateColorAsState(accent, tween(FADE), label = "mode") }
}

/** On is shown with a dot as well, not only by colour. */
@Composable
private fun Mode(icon: Int, label: String, on: Boolean, lit: Color, badge: String? = null, onClick: () -> Unit) = Box(contentAlignment = Alignment.Center) {
    IconAction(icon, label, tint = if (on) lit else soft().copy(alpha = 0.6f), still = true, onClick = onClick)
    if (badge != null) Text(badge, Modifier.align(Alignment.TopEnd).padding(top = 6.dp, end = 8.dp), lit, style = Type.label.copy(fontSize = Type.label.fontSize * 0.85f))
    if (on) Box(Modifier.align(Alignment.BottomCenter).padding(bottom = 5.dp).size(4.dp).background(lit, CircleShape))
}

@Composable
private fun WordsOrQueue(
    graph: Graph, song: Song, page: PlayerPage, playing: Boolean, panel: PanelColors, onPage: (PlayerPage) -> Unit, onClose: () -> Unit,
) = Column(Modifier.fillMaxSize()) {
    val actions = LocalActions.current
    val stars by graph.library.starredIds.collectAsState()
    Row(
        Modifier.fillMaxWidth().padding(start = 16.dp, end = 18.dp, top = 4.dp, bottom = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(Modifier.weight(1f).clip(RoundedCornerShape(16.dp)).clickable(onClickLabel = "Show cover") { onPage(PlayerPage.Cover) }.padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Cover(song.coverArt, 46.dp, shape = RoundedCornerShape(14.dp), icon = song.icon)
            Column(Modifier.padding(start = 12.dp)) {
                SlidingLine(song.title, playing, Type.artist.copy(fontWeight = FontWeight.SemiBold))
                SlidingLine(song.subtitle, playing, Type.small.copy(fontSize = Type.button.fontSize), soft())
            }
        }
        if (song.music) PanelHeart(song.id in stars, panel) { actions.star(song.id, StarKind.Song) }
        PanelAction(R.drawable.ic_arrow_down_01, "Close player", panel, size = 24.dp, onClick = onClose)
    }
    val pages = listOf(PlayerPage.Lyrics, PlayerPage.Queue)
    Segments(
        listOf("Lyrics", "Up next"), pages.indexOf(page),
        Modifier.padding(horizontal = 20.dp, vertical = 4.dp).border(1.dp, palette.edge, RoundedCornerShape(24.dp)),
        corner = 24.dp, back = panel.color, chosen = panel.chosen, rest = palette.text,
    ) { onPage(pages[it]) }
    Box(Modifier.weight(1f).fillMaxWidth()) { if (page == PlayerPage.Lyrics) LyricsPage(graph, song) else QueuePage(graph, panel.color) }
    Seek(graph.playback, song.live)
    Controls(graph, playing, small = true)
    // Low screens keep the space for the lyrics and the queue.
    val height = LocalConfiguration.current.screenHeightDp
    if (height > 600) Spacer(Modifier.height((height * 0.065f).dp))
}

private fun Modifier.fadedEdges() = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent {
    drawContent()
    drawRect(Brush.verticalGradient(0f to Color.Transparent, 0.1f to Color.Black, 0.88f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
}

@Composable
private fun LyricsPage(graph: Graph, song: Song) {
    var attempt by remember { mutableStateOf(0) }
    val found by produceState<Result<Lyrics?>?>(null, song.id, attempt) {
        value = graph.library.savedLyrics(song)?.let { Result.success(it) }
        value = try {
            Result.success(graph.library.lyrics(song))
        } catch (error: IOException) {
            Result.failure(error)
        }
    }
    val result = found ?: return Busy()
    val lyrics = result.getOrElse { return Failed(it) { attempt++ } }
    if (lyrics == null || lyrics.isEmpty) return Notice("No lyrics for this song.")
    if (!lyrics.synced) return LazyColumn(Modifier.fillMaxSize().fadedEdges(), contentPadding = PaddingValues(24.dp)) {
        items(lyrics.lines) { Text(it.text, Modifier.padding(vertical = 4.dp), style = Type.lyric.copy(fontSize = 19.sp, lineHeight = 27.sp, letterSpacing = 0.em)) }
    }
    val view = LocalView.current
    androidx.compose.runtime.DisposableEffect(Unit) {
        view.keepScreenOn = true
        onDispose { view.keepScreenOn = false }
    }
    val now = lyricsClock(graph.playback, everyFrame = lyrics.hasWords)
    val line by remember(lyrics, now) { derivedStateOf { lyrics.lineShownAt(now.value.toLong()) } }
    val scroll = rememberScrollState()
    val tops = remember(lyrics) { FloatArray(lyrics.lines.size) }
    var touched by remember { mutableLongStateOf(0) }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val third = constraints.maxHeight / 3
        val tail = maxHeight * 2 / 3
        LaunchedEffect(line, lyrics, third) {
            // Someone reading ahead is left alone for a few seconds.
            if (System.currentTimeMillis() - touched < 4000) return@LaunchedEffect
            // The lines have no place until they are measured.
            snapshotFlow { scroll.maxValue }.first { it != Int.MAX_VALUE }
            scroll.animateScrollTo((tops[line.coerceAtLeast(0)] - third).roundToInt().coerceAtLeast(0), glide)
        }
        Column(
            Modifier.fillMaxSize().fadedEdges().pointerInput(Unit) {
                awaitPointerEventScope { while (true) if (awaitPointerEvent(androidx.compose.ui.input.pointer.PointerEventPass.Initial).changes.any { it.position != it.previousPosition }) touched = System.currentTimeMillis() }
            }.verticalScroll(scroll),
        ) {
            Spacer(Modifier.height(48.dp))
            lyrics.lines.forEachIndexed { i, text ->
                LyricRow(text, i == line, Lyrics.strength(i, line), now, Modifier.onPlaced { tops[i] = it.positionInParent().y }) {
                    touched = 0
                    graph.playback.seekTo(text.startMs ?: 0)
                }
            }
            // Lets the last lines reach the place of the one being sung.
            Spacer(Modifier.height(tail))
        }
    }
}

/** The same movements as on the desktop: a spring that takes a quarter of a second and does not bounce. */
private val glide = spring<Float>(Spring.DampingRatioNoBouncy, (2 * PI / 0.25).pow(2).toFloat())
private val fade = tween<Float>(250, easing = CubicBezierEasing(0.22f, 1f, 0.36f, 1f))

@Composable
private fun LyricRow(line: LyricLine, sings: Boolean, strength: Float, now: State<Double>, modifier: Modifier, onClick: () -> Unit) {
    val alpha by animateFloatAsState(strength, fade, label = "line")
    var layout by remember(line) { mutableStateOf<TextLayoutResult?>(null) }
    val sung = remember(line, layout, sings) { layout?.takeIf { sings && line.words.isNotEmpty() }?.let { SungLine(it, line, now) } }
    Text(
        line.text.ifBlank { "♪" },
        modifier.fillMaxWidth().clickable(remember { MutableInteractionSource() }, null, onClick = onClick)
            .padding(horizontal = 24.dp, vertical = 9.dp).graphicsLayer { this.alpha = if (sung == null) alpha else 1f }
            .drawWithContent {
                if (sung == null) drawContent() else with(sung) { draw() }
            },
        style = Type.lyric,
        onTextLayout = { layout = it },
    )
}

/** Where the song is, in milliseconds, for the lyrics. With [everyFrame] it moves as evenly as the screen does. */
@Composable
private fun lyricsClock(playback: Playback, everyFrame: Boolean): State<Double> {
    val at = position(playback, 100)
    val playing by playback.playing.collectAsState()
    val status by playback.status.collectAsState()
    val now = remember(playback) { mutableDoubleStateOf(playback.position.toDouble()) }
    if (everyFrame && playing && status == Status.Ready) LaunchedEffect(playback) {
        val clock = SmoothClock()
        var drawn = 0L
        while (true) withFrameNanos {
            // Sixty times a second is already smooth; faster screens would only draw it twice.
            if (it - drawn > 12_000_000) {
                drawn = it
                now.doubleValue = clock.at(it, playback.position)
            }
        }
    } else LaunchedEffect(at.value) { now.doubleValue = at.value.toDouble() }
    return now
}

/** Draws a line with what has been sung lit and a soft edge where the voice is. The rest looks like the next line. */
private class SungLine(private val text: TextLayoutResult, line: LyricLine, now: State<Double>) {
    private val sweep = Sweep(line, FloatArray(line.text.length) { text.getBoundingBox(it).width })
    private val lit = text.layoutInput.style.color
    private val dim = lit.copy(alpha = lit.alpha * Lyrics.UNSUNG)

    /** Stays the same while the voice rests, and then nothing is drawn again. */
    private val reached by derivedStateOf { sweep.at(now.value) }

    fun DrawScope.draw() {
        val sung = reached
        val at = sung.toInt()
        val edge = 14.dp.toPx()
        for (row in 0 until text.lineCount) {
            val first = text.getLineStart(row)
            val last = text.getLineEnd(row, visibleEnd = true)
            clipRect(top = text.getLineTop(row), bottom = text.getLineBottom(row), left = -size.width, right = size.width * 2) {
                if (sung >= last) drawText(text, lit)
                else if (sung <= first) drawText(text, dim)
                else {
                    val letter = text.getBoundingBox(at)
                    val back = text.getBidiRunDirection(at) == ResolvedTextDirection.Rtl
                    val voice = if (back) letter.right - letter.width * (sung - at) else letter.left + letter.width * (sung - at)
                    // The whole edge starts outside the row and ends outside it, so nothing lights up at once.
                    val left = text.getLineLeft(row)
                    val x = voice + edge * (2 * (voice - left) / (text.getLineRight(row) - left).coerceAtLeast(1f) - 1)
                    drawText(text, Brush.horizontalGradient(if (back) listOf(dim, lit) else listOf(lit, dim), x - edge, x + edge))
                }
            }
        }
    }
}
