package loom.ui

import android.content.Context
import androidx.annotation.DrawableRes
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import java.util.Locale
import loom.R
import loom.data.CoverSize
import loom.data.coverRequest

val palette: Palette @Composable get() = LocalPalette.current

@Composable
fun Glyph(@DrawableRes icon: Int, modifier: Modifier = Modifier, size: Dp = 22.dp, tint: Color = LocalContentColor.current, label: String? = null) =
    Icon(painterResource(icon), label, modifier.size(size), tint)

/** An icon with a touch area of at least 48 dp. */
@Composable
fun IconAction(
    @DrawableRes icon: Int, label: String, modifier: Modifier = Modifier,
    size: Dp = 22.dp, tint: Color = LocalContentColor.current, enabled: Boolean = true, still: Boolean = false, onClick: () -> Unit,
) {
    val touches = remember { MutableInteractionSource() }
    Box(
        modifier.size(48.dp).clip(if (still) CircleShape else roundShape(touches, 48.dp))
            .clickable(touches, LocalIndication.current, enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) { Glyph(icon, size = size, tint = if (enabled) tint else tint.copy(alpha = 0.35f), label = label) }
}

/** A circle, or a pill, as high as [height] that becomes a rounded square while it is pressed. */
@Composable
fun roundShape(touches: InteractionSource, height: Dp): Shape {
    val pressed by touches.collectIsPressedAsState()
    val corner by animateDpAsState(if (pressed) 14.dp else height / 2, spring(0.7f, 600f), label = "corner")
    return RoundedCornerShape(corner)
}

val Palette.edge get() = text.copy(alpha = 0.08f)

/** An icon on a round [back]. Its touch area is of at least 48 dp. */
@Composable
fun RoundAction(
    @DrawableRes icon: Int, label: String, modifier: Modifier = Modifier, side: Dp = 44.dp, size: Dp = 22.dp,
    tint: Color = palette.text, back: Color = palette.raised, edge: Color = palette.edge, onClick: () -> Unit,
) {
    val touches = remember { MutableInteractionSource() }
    val shape = roundShape(touches, side)
    Box(modifier.size(48.dp).clip(shape).clickable(touches, LocalIndication.current, role = Role.Button, onClick = onClick), contentAlignment = Alignment.Center) {
        Box(Modifier.size(side).background(back, shape).border(1.dp, edge, shape), contentAlignment = Alignment.Center) {
            Glyph(icon, size = size, tint = tint, label = label)
        }
    }
}

/** Turns a plus into a cross. */
fun Modifier.rotated45() = graphicsLayer { rotationZ = 45f }

@Composable
fun Line(text: String, style: TextStyle = Type.item, color: Color = LocalContentColor.current, modifier: Modifier = Modifier) =
    Text(text, modifier, style = style, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis)

@Composable
fun Cover(id: String?, size: Dp, modifier: Modifier = Modifier, shape: Shape = RoundedCornerShape(13.dp), icon: Int = R.drawable.ic_music_note_01, large: Boolean = false) =
    CoverBox(id, modifier.size(size), shape, icon, large, size * 0.42f)

@Composable
fun CoverBox(id: String?, modifier: Modifier, shape: Shape, icon: Int = R.drawable.ic_music_note_01, large: Boolean = false, iconSize: Dp = 40.dp) {
    val context = LocalContext.current
    Box(modifier.clip(shape).background(palette.page).background(palette.veil), contentAlignment = Alignment.Center) {
        val request = remember(id, large) { id?.let { coverRequest(context, it, if (large) CoverSize.Large else CoverSize.Small) } }
        Glyph(icon, size = iconSize, tint = palette.muted.copy(alpha = 0.6f))
        if (request != null) AsyncImage(request, null, Modifier.matchParentSize(), contentScale = ContentScale.Crop)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ItemRow(
    title: String, subtitle: String?, modifier: Modifier = Modifier,
    onClick: (() -> Unit)? = null, onLongClick: (() -> Unit)? = null,
    playing: Boolean = false, downloaded: Boolean = false, enabled: Boolean = true,
    cover: @Composable () -> Unit = {}, trailing: @Composable RowScope.() -> Unit = {},
) {
    val p = palette
    val shape = RoundedCornerShape(12.dp)
    Row(
        modifier.fillMaxWidth().padding(horizontal = 10.dp).clip(shape)
            .background(if (playing) p.playingRow else Color.Transparent)
            .then(if (onClick != null) Modifier.combinedClickable(onLongClick = onLongClick, onClick = onClick) else Modifier)
            .heightIn(min = 58.dp).padding(start = 10.dp, top = 7.dp, bottom = 7.dp, end = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        cover()
        Column(Modifier.weight(1f)) {
            Line(title, color = if (playing) p.accent else if (enabled) p.text else p.muted)
            if (subtitle != null || downloaded) Row(verticalAlignment = Alignment.CenterVertically) {
                if (downloaded) DownloadedMark(Modifier.padding(end = 6.dp))
                Line(subtitle.orEmpty(), Type.small, p.muted)
            }
        }
        trailing()
    }
}

@Composable
fun DownloadedMark(modifier: Modifier = Modifier) =
    Box(modifier.size(15.dp).background(palette.accent, CircleShape), contentAlignment = Alignment.Center) {
        Glyph(R.drawable.ic_tick_02, size = 12.dp, tint = palette.page, label = "Downloaded")
    }

@Composable
fun Section(text: String, modifier: Modifier = Modifier, trailing: @Composable () -> Unit = {}) = Row(
    modifier.fillMaxWidth().padding(start = 20.dp, end = 12.dp, top = 16.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically,
) {
    Text(text, Modifier.weight(1f), style = Type.label, color = palette.muted)
    trailing()
}

@Composable
fun BigButton(
    text: String, modifier: Modifier = Modifier, @DrawableRes icon: Int? = null, filled: Boolean = true, enabled: Boolean = true, small: Boolean = false,
    side: Dp = if (small) 16.dp else 20.dp, onClick: () -> Unit,
) {
    val p = palette
    val color = if (filled) p.page else p.text
    val high = if (small) 40.dp else 48.dp
    val touches = remember { MutableInteractionSource() }
    Row(
        modifier.heightIn(min = high).clip(roundShape(touches, high))
            .background(if (filled) p.text.copy(alpha = if (enabled) 1f else 0.4f) else p.veil)
            .clickable(touches, LocalIndication.current, enabled, role = Role.Button, onClick = onClick).padding(horizontal = side),
        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Glyph(icon, size = 18.dp, tint = color)
        Line(text, Type.button, color)
    }
}

private val REST = listOf(0.5f, 0.9f, 0.35f)

/** Three small bars that move only while music sounds. */
@Composable
fun PlayingBars(moving: Boolean, modifier: Modifier = Modifier, color: Color = palette.accent) {
    val time = slowClock(moving, 66)
    Canvas(modifier.size(13.dp, 14.dp).graphicsLayer().semantics { contentDescription = "Now playing" }) {
        val t = time.value
        repeat(3) { i ->
            // Up and down, each bar at its own pace.
            val beat = 1100 - i * 150
            val at = (t + i * 350f) / beat % 2
            val part = 0.25f + 0.75f * FastOutSlowInEasing.transform(if (at > 1) 2 - at else at)
            val h = size.height * if (moving) part else REST[i]
            drawRoundRect(color, Offset(i * 5.dp.toPx(), size.height - h), Size(3.dp.toPx(), h), CornerRadius(1.dp.toPx()))
        }
    }
}

@Composable
fun Ring(progress: Float, modifier: Modifier = Modifier, size: Dp = 46.dp, @DrawableRes icon: Int, label: String, tint: Color = LocalContentColor.current, onClick: () -> Unit) {
    val p = palette
    Box(
        modifier.size(size).clip(CircleShape).clickable(role = Role.Button, onClick = onClick), contentAlignment = Alignment.Center,
    ) {
        Canvas(Modifier.matchParentSize()) {
            val w = 2.5.dp.toPx()
            val box = Size(this.size.width - w, this.size.height - w)
            drawArc(p.track, 0f, 360f, false, Offset(w / 2, w / 2), box, style = Stroke(w))
            if (progress > 0) drawArc(p.accent, -90f, 360f * progress, false, Offset(w / 2, w / 2), box, style = Stroke(w, cap = StrokeCap.Round))
        }
        Glyph(icon, size = 20.dp, label = label, tint = tint)
    }
}

@Composable
fun Spinner(modifier: Modifier = Modifier, size: Dp = 18.dp, color: Color = palette.text) =
    CircularProgressIndicator(modifier.size(size), color, 2.dp, palette.track)

@Composable
fun Notice(text: String, modifier: Modifier = Modifier, action: String? = null, onAction: () -> Unit = {}) = Column(
    modifier.fillMaxWidth().padding(32.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(16.dp),
) {
    Text(text, style = Type.body, color = palette.muted, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
    if (action != null) BigButton(action, filled = false, onClick = onAction)
}

@Composable
fun Busy(modifier: Modifier = Modifier) = Box(modifier.fillMaxWidth().padding(40.dp), contentAlignment = Alignment.Center) { Spinner(size = 26.dp) }

fun clock(seconds: Long): String = when {
    seconds >= 3600 -> "%d:%02d:%02d".format(Locale.US, seconds / 3600, seconds / 60 % 60, seconds % 60)
    else -> "%d:%02d".format(Locale.US, seconds / 60, seconds % 60)
}

fun count(n: Int, one: String, many: String = one + "s"): String = "%,d %s".format(Locale.US, n, if (n == 1) one else many)

fun bytes(n: Long): String = when {
    n >= 1L shl 30 -> "%.1f GB".format(Locale.US, n / (1L shl 30).toDouble())
    n >= 1L shl 20 -> "${n shr 20} MB"
    else -> "${n shr 10} KB"
}

fun Throwable.friendly(context: Context): String {
    val offline = loom.data.Link.None == (context.applicationContext as loom.LoomApp).graph.network.link.value
    return when {
        this is loom.core.ServerException && badLogin -> "Wrong username or password"
        this is loom.core.ServerException -> message ?: "The server rejected the request"
        offline -> "You're offline"
        else -> "Can't reach the server"
    }
}
