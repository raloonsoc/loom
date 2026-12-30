package loom.ui

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import loom.core.Marquee

private const val FRAME_MS = 33L

/** One line that slides while [moving], if it does not fit. */
@Composable
fun SlidingLine(text: String, moving: Boolean, style: TextStyle = Type.item, color: Color = LocalContentColor.current) =
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val whole = LocalTextStyle.current.merge(style)
        val measurer = rememberTextMeasurer(cacheSize = 1)
        val layout = remember(text, whole, measurer) { measurer.measure(text, whole, softWrap = false, maxLines = 1) }
        val context = LocalContext.current
        val still = remember(moving, text) { calm(context) }
        if (moving && !still && layout.size.width > constraints.maxWidth) key(text) { Strip(text, layout, color) }
        else Line(text, style, color)
    }

/** The text and a copy that comes after it. Only drawn again as it moves, never measured. */
@Composable
private fun Strip(text: String, layout: TextLayoutResult, color: Color) {
    val time = slowClock(true, FRAME_MS)
    val density = LocalDensity.current
    Spacer(
        Modifier.fillMaxWidth().height(with(density) { layout.size.height.toDp() }).semantics { this.text = AnnotatedString(text) }.clipToBounds().drawBehind {
            val width = layout.size.width.toFloat()
            val x = -Marquee.offset(time.value, width / this.density) * this.density
            drawText(layout, color, Offset(x, 0f))
            drawText(layout, color, Offset(x + width + Marquee.GAP * this.density, 0f))
        },
    )
}
