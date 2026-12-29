package bloom.ui

import android.content.Context
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings.Global
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.produceState
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/** False for what the player covers: nothing there needs to move. */
val LocalInView = staticCompositionLocalOf { true }

/**
 * Milliseconds that pass while [moving] and on screen, in steps of [everyMs]. An ordinary animation
 * redraws the screen up to 120 times a second for as long as music plays, which small or slow
 * movements do not need.
 */
@Composable
fun slowClock(moving: Boolean, everyMs: Long): State<Long> {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val on = moving && LocalInView.current
    return produceState(0L, on) {
        if (!on) return@produceState
        owner.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (calm(context)) delay(5000)
            var last = SystemClock.uptimeMillis()
            while (true) {
                beat(everyMs)
                val now = SystemClock.uptimeMillis()
                value += now - last
                last = now
            }
        }
    }
}

/**
 * Waits for the next multiple of [everyMs], the same moment for everyone, so that things that move at the
 * same pace share one redraw of the screen instead of asking for one each.
 */
suspend fun beat(everyMs: Long) = withContext(Dispatchers.Main) { delay(everyMs - SystemClock.uptimeMillis() % everyMs) }

private fun calm(context: Context) = context.getSystemService(PowerManager::class.java).isPowerSaveMode ||
    Global.getFloat(context.contentResolver, Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
