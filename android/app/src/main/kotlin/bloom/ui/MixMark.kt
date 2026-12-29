package bloom.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import bloom.playback.Playback
import kotlin.math.PI
import kotlin.math.cos

/** Shown only while AutoMix joins two songs: two circles that slowly meet and part. */
@Composable
fun MixMark(playback: Playback, modifier: Modifier = Modifier, named: Boolean = true) {
    val mixing by playback.mixing.collectAsState()
    AnimatedVisibility(mixing, modifier, fadeIn(tween(600)), fadeOut(tween(600))) {
        val playing by playback.playing.collectAsState()
        val time = slowClock(playing, 50)
        val color = palette.accent
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Canvas(Modifier.size(22.dp, 15.dp).then(if (named) Modifier else Modifier.semantics { contentDescription = "AutoMix" })) {
                val unit = size.width / 36
                val near = (1 - cos(2 * PI * time.value / 2800).toFloat()) * 2 * unit
                val radius = 8.5f * unit
                drawCircle(color, radius, Offset(12 * unit + near, center.y), style = Stroke(2 * unit))
                drawCircle(color, radius, Offset(24 * unit - near, center.y), alpha = 0.9f)
            }
            if (named) Text("AutoMix", style = Type.label, color = color)
        }
    }
}
