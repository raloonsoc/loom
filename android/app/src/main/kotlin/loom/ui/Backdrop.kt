package loom.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.layout
import androidx.compose.ui.unit.Constraints
import loom.Graph
import loom.core.Drift
import loom.core.Ground
import loom.core.glowOf

/** How long the colours of one cover take to become those of the next. */
internal const val FADE = 900
/** The colours move so little in this time that no step can be seen. */
private const val FRAME_MS = 66L
private const val SHRINK = 8

/**
 * The cover's colours drifting slowly, like in Loom. Drawn as three soft gradients, which is far
 * cheaper than blurring, in a small picture stretched over the screen: it looks the same and what
 * moves in front does not make them be drawn again.
 */
@Composable
fun Backdrop(cover: String?, moving: Boolean, modifier: Modifier = Modifier) {
    val p = palette
    val target = rememberCoverColors(cover)?.map(::Color)
    val c0 = animateColorAsState(target?.get(0) ?: p.muted, tween(FADE), label = "backdrop0")
    val c1 = animateColorAsState(target?.get(1) ?: p.muted, tween(FADE), label = "backdrop1")
    val c2 = animateColorAsState(target?.get(2) ?: p.muted, tween(FADE), label = "backdrop2")
    val time = slowClock(moving, FRAME_MS)
    val small = remember {
        Modifier.layout { canvas, room ->
            val picture = canvas.measure(Constraints.fixed(room.maxWidth / SHRINK + 1, room.maxHeight / SHRINK + 1))
            layout(room.maxWidth, room.maxHeight) {
                picture.placeWithLayer(0, 0) {
                    transformOrigin = TransformOrigin(0f, 0f)
                    scaleX = room.maxWidth.toFloat() / picture.width
                    scaleY = room.maxHeight.toFloat() / picture.height
                    compositingStrategy = CompositingStrategy.Offscreen
                }
            }
        }
    }
    Canvas(modifier.fillMaxSize().then(small)) {
        val turn = (time.value % Drift.PERIOD_MS).toDouble() / Drift.PERIOD_MS
        val a = c0.value
        val b = c1.value
        val c = c2.value
        drawRect(lerp(a, p.page, if (p.dark) 0.64f else 0.76f))
        val radius = size.maxDimension * 0.52f
        val baseStrength = if (p.dark) 0.42f else 0.40f
        for (i in Drift.colors) {
            val color = when (i) {
                0 -> a
                1 -> b
                else -> c
            }
            val (x, y) = Drift.center(i, turn)
            val center = Offset(x.toFloat() * size.width, y.toFloat() * size.height)
            val strength = if (i == 1) baseStrength * 0.75f else baseStrength
            drawCircle(
                Brush.radialGradient(
                    0f to color.copy(alpha = strength), 0.35f to color.copy(alpha = strength * 0.62f),
                    0.7f to color.copy(alpha = strength * 0.17f), 1f to color.copy(alpha = 0f), center = center, radius = radius,
                ),
                radius, center,
            )
        }
        // Keeps white text readable over bright covers.
        if (p.dark) drawRect(p.page.copy(alpha = 0.28f))
    }
}

/** The colours of the current song at the top of a page. Without a song or a cover there are none. */
@Composable
fun Glow(graph: Graph) = Lights(rememberSongColors(graph))

@Composable
private fun rememberSongColors(graph: Graph): List<Int>? {
    val queue = graph.playback.queue.collectAsState()
    val cover by remember { derivedStateOf { queue.value.current?.song?.coverArt } }
    return rememberCoverColors(cover)
}

@Composable
private fun Lights(colors: List<Int>?) {
    val ground = if (palette.dark) Ground.Dark else Ground.Light
    fun tone(i: Int) = colors?.getOrNull(i)?.let { Color(glowOf(it, ground)) } ?: Color(ground.page)
    val left = animateColorAsState(tone(0), tween(FADE), label = "left")
    val right = animateColorAsState(tone(1), tween(FADE), label = "right")
    Canvas(Modifier.fillMaxSize()) {
        light(left.value, Offset(0.12f * size.width, 0f), 0.86f * size.width, 0.37f * size.height)
        light(right.value.copy(alpha = 0.85f), Offset(size.width, 0.34f * size.height), 0.67f * size.width, 0.34f * size.height)
    }
}

/** A page lit with [colors], also behind the clock. The accent of the current song can be read on it. */
@Composable
fun LitPage(graph: Graph, colors: List<Int>?, content: @Composable () -> Unit) = TintedPage(colors, rememberSongColors(graph)) {
    Box(Modifier.fillMaxSize()) {
        Lights(colors)
        Box(Modifier.statusBarsPadding()) { content() }
    }
}

private fun DrawScope.light(color: Color, center: Offset, wide: Float, high: Float) = scale(1f, high / wide, center) {
    drawCircle(Brush.radialGradient(listOf(color, color.copy(alpha = 0f)), center, wide), wide, center)
}
