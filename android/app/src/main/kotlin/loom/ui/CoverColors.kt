package loom.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.annotation.DrawableRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.core.graphics.scale
import coil3.SingletonImageLoader
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import loom.core.coverColors
import loom.data.CoverSize
import loom.data.coverRequest

private const val SIDE = 24

private val known = LruCache<String, List<Int>>(48)

/** The three colours of [cover]. Those of the cover before it stay until they are known. */
@Composable
fun rememberCoverColors(cover: String?): List<Int>? = rememberCoverColors(listOfNotNull(cover))

/** Those of all the [covers] together. */
@Composable
fun rememberCoverColors(covers: List<String>): List<Int>? = rememberColors(covers.joinToString("|").ifEmpty { null }) { load(it, covers) }

/** Those of a picture of the app. */
@Composable
fun rememberPictureColors(@DrawableRes picture: Int): List<Int>? = rememberColors("drawable/$picture") { load(it, picture) }

@Composable
private fun rememberColors(key: String?, load: suspend (Context) -> List<Int>?): List<Int>? {
    val context = LocalContext.current
    var colors by remember { mutableStateOf(key?.let(known::get)) }
    LaunchedEffect(key) { colors = key?.let { known[it] ?: load(context)?.also { new -> known.put(key, new) } } }
    return colors
}

private suspend fun load(context: Context, covers: List<String>): List<Int>? {
    val found = coroutineScope { covers.map { async { picture(context, it) } }.awaitAll() }.filterNotNull()
    return if (found.isEmpty()) null else withContext(Dispatchers.Default) { colorsOf(found) }
}

private suspend fun picture(context: Context, cover: String): Bitmap? {
    val request = coverRequest(context, cover, CoverSize.Small)?.newBuilder()?.allowHardware(false)?.build() ?: return null
    return (SingletonImageLoader.get(context).execute(request) as? SuccessResult)?.image?.toBitmap()
}

private suspend fun load(context: Context, @DrawableRes picture: Int): List<Int>? = withContext(Dispatchers.Default) {
    // It is large, and only its colors are needed.
    BitmapFactory.decodeResource(context.resources, picture, BitmapFactory.Options().apply { inSampleSize = 8 })?.let { colorsOf(listOf(it)) }
}

private fun colorsOf(pictures: List<Bitmap>): List<Int> {
    val pixels = IntArray(SIDE * SIDE * pictures.size)
    pictures.forEachIndexed { i, picture -> picture.scale(SIDE, SIDE).getPixels(pixels, i * SIDE * SIDE, SIDE, 0, 0, SIDE, SIDE) }
    return coverColors(pixels)
}
