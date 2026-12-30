package loom.ui

import android.content.Context
import android.util.LruCache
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
import kotlinx.coroutines.withContext
import loom.core.coverColors
import loom.data.CoverSize
import loom.data.coverRequest

private const val SIDE = 24

private val known = LruCache<String, List<Int>>(48)

/** The three colours of [cover]. Those of the cover before it stay until they are known. */
@Composable
fun rememberCoverColors(cover: String?): List<Int>? {
    val context = LocalContext.current
    var colors by remember { mutableStateOf(cover?.let(known::get)) }
    LaunchedEffect(cover) { colors = cover?.let { load(context, it) } }
    return colors
}

private suspend fun load(context: Context, cover: String): List<Int>? {
    known[cover]?.let { return it }
    val request = coverRequest(context, cover, CoverSize.Small)?.newBuilder()?.allowHardware(false)?.build() ?: return null
    val image = (SingletonImageLoader.get(context).execute(request) as? SuccessResult)?.image ?: return null
    return withContext(Dispatchers.Default) {
        val pixels = IntArray(SIDE * SIDE)
        image.toBitmap().scale(SIDE, SIDE).getPixels(pixels, 0, SIDE, 0, 0, SIDE, SIDE)
        coverColors(pixels)
    }.also { known.put(cover, it) }
}
