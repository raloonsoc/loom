package bloom.ui

import android.content.Context
import android.graphics.Bitmap
import android.util.LruCache
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Constraints
import androidx.core.graphics.ColorUtils
import androidx.core.graphics.scale
import bloom.data.CoverSize
import bloom.data.coverRequest
import coil3.SingletonImageLoader
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

private const val FADE = 900
private const val PERIOD_MS = 36_000f
/** The colours move so little in this time that no step can be seen. */
private const val FRAME_MS = 200L
private const val SHRINK = 8
private val anchors = listOf(Offset(0.12f, 0.12f), Offset(0.9f, 0.32f), Offset(0.45f, 0.88f))

/**
 * The cover's colours drifting slowly, like in Loom. Drawn as three soft gradients, which is far
 * cheaper than blurring, in a small picture stretched over the screen: it looks the same and what
 * moves in front does not make them be drawn again.
 */
@Composable
fun Backdrop(cover: String?, moving: Boolean, modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val p = palette
    var colors by remember { mutableStateOf<List<Color>?>(null) }
    LaunchedEffect(cover) { colors = cover?.let { coverColors(context, it) } }
    val target = colors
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
        val turn = time.value % PERIOD_MS / PERIOD_MS
        val a = c0.value
        val b = c1.value
        val c = c2.value
        drawRect(lerp(a, p.page, if (p.dark) 0.64f else 0.76f))
        val radius = size.maxDimension * 0.52f
        val baseStrength = if (p.dark) 0.42f else 0.40f
        for (i in 0..2) {
            val color = when (i) {
                0 -> a
                1 -> b
                else -> c
            }
            val angle = (turn + i / 3f) * 2 * PI.toFloat()
            val center = Offset((anchors[i].x + 0.12f * sin(angle)) * size.width, (anchors[i].y + 0.09f * cos(angle)) * size.height)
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

private val paletteCache = LruCache<String, List<Color>>(48)

private suspend fun coverColors(context: Context, cover: String): List<Color>? {
    paletteCache[cover]?.let { return it }
    val request = coverRequest(context, cover, CoverSize.Small)?.newBuilder()?.allowHardware(false)?.build() ?: return null
    val image = (SingletonImageLoader.get(context).execute(request) as? SuccessResult)?.image ?: return null
    return withContext(Dispatchers.Default) { dominant(image.toBitmap().scale(24, 24)) }.also { paletteCache.put(cover, it) }
}

/** Groups similar pixels and picks three groups that are common, colourful and unlike each other. */
private fun dominant(bitmap: Bitmap): List<Color> {
    class Group(var n: Int = 0, var r: Int = 0, var g: Int = 0, var b: Int = 0)

    val pixels = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    val groups = HashMap<Int, Group>()
    for (pixel in pixels) {
        val r = pixel shr 16 and 255
        val g = pixel shr 8 and 255
        val b = pixel and 255
        groups.getOrPut((r shr 5 shl 6) or (g shr 5 shl 3) or (b shr 5)) { Group() }.let {
            it.n++
            it.r += r
            it.g += g
            it.b += b
        }
    }
    val hsl = FloatArray(3)
    val ranked = groups.values.map {
        val color = android.graphics.Color.rgb(it.r / it.n, it.g / it.n, it.b / it.n)
        ColorUtils.colorToHSL(color, hsl)
        color to it.n * (0.15f + hsl[1] * (1 - kotlin.math.abs(2 * hsl[2] - 1)))
    }.sortedByDescending { it.second }.map { it.first }
    val chosen = mutableListOf(ranked.first())
    for (color in ranked) if (chosen.size < 3 && chosen.all { distance(it, color) > 70 }) chosen += color
    while (chosen.size < 3) chosen += chosen.first()
    return chosen.map(::Color)
}

private fun distance(a: Int, b: Int): Int =
    kotlin.math.abs((a shr 16 and 255) - (b shr 16 and 255)) +
        kotlin.math.abs((a shr 8 and 255) - (b shr 8 and 255)) +
        kotlin.math.abs((a and 255) - (b and 255))
