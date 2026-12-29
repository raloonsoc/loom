package loom.wear

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Image
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import kotlinx.coroutines.launch

val Green = Color(0xFF8BD14A)
val White = Color(0xFFF5F5F7)
val Muted = Color(0xFFA8A8B1)
val Soft = Color(0xC4FFFFFF)
val Card = Color(0xFF242429)
val GreenCard = Color(0xFF2A4A14)
val Night = Color(0xFF111111)

private val Inter = FontFamily(Font(R.font.inter_medium, FontWeight.Medium), Font(R.font.inter_bold, FontWeight.Bold))

fun type(size: Float, bold: Boolean = false, color: Color = White) =
    TextStyle(color, size.sp, if (bold) FontWeight.Bold else FontWeight.Medium, fontFamily = Inter, lineHeight = (size * 1.2f).sp)

object Type {
    val title = type(15f, true)
    val row = type(13f, true)
    val note = type(11f, color = Muted)
}

@Composable
fun Text(text: String, style: TextStyle, modifier: Modifier = Modifier, lines: Int = 1, center: Boolean = false) =
    BasicText(text, modifier, if (center) style.copy(textAlign = TextAlign.Center) else style, maxLines = lines, overflow = TextOverflow.Ellipsis)

@Composable
fun Glyph(@DrawableRes icon: Int, size: Dp, tint: Color = White, modifier: Modifier = Modifier) =
    Image(painterResource(icon), null, modifier.size(size), colorFilter = ColorFilter.tint(tint))

@Composable
fun RoundAction(
    @DrawableRes icon: Int, label: String, size: Dp, glyph: Dp, modifier: Modifier = Modifier, back: Color = Color(0x24FFFFFF), tint: Color = White, onClick: () -> Unit,
) {
    val touch = remember { MutableInteractionSource() }
    val pressed by touch.collectIsPressedAsState()
    val press = animateFloatAsState(if (pressed) 0.86f else 1f, spring(dampingRatio = 0.5f, stiffness = 700f), label = "press")
    Box(
        modifier.graphicsLayer {
            scaleX = press.value
            scaleY = press.value
        }.size(size).clip(CircleShape).background(back)
            .clickable(touch, LocalIndication.current, role = Role.Button, onClick = onClick).semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { ChangingGlyph(icon, glyph, tint) }
}

/** When it turns into another one, the new icon grows out of the old. */
@Composable
fun ChangingGlyph(@DrawableRes icon: Int, size: Dp, tint: Color = White) {
    val grow = remember { Animatable(1f) }
    var shown by remember { mutableIntStateOf(icon) }
    LaunchedEffect(icon) {
        if (icon == shown) return@LaunchedEffect
        shown = icon
        grow.snapTo(0.55f)
        grow.animateTo(1f, spring(dampingRatio = 0.55f, stiffness = 600f))
    }
    Glyph(icon, size, tint, Modifier.graphicsLayer {
        scaleX = grow.value
        scaleY = grow.value
    })
}

@Composable
fun Cover(id: String?, px: Int, modifier: Modifier, shape: Shape, back: Color = Card) {
    Box(modifier.clip(shape).background(back)) {
        if (id != null) AsyncImage(remember(id, px) { Art(id, px) }, null, Modifier.matchParentSize(), contentScale = ContentScale.Crop)
    }
}

/** A wide button of the home screen and other short lists. */
@Composable
fun Chip(title: String, note: String?, onClick: () -> Unit, modifier: Modifier = Modifier, back: Color = Card, end: @Composable RowScope.() -> Unit = { }, start: @Composable () -> Unit) = Row(
    modifier.fillMaxWidth().height(46.dp).clip(RoundedCornerShape(23.dp)).background(back)
        .clickable(role = Role.Button, onClick = onClick).padding(start = 6.dp, end = 14.dp),
    Arrangement.spacedBy(9.dp), Alignment.CenterVertically,
) {
    start()
    Column(Modifier.weight(1f)) {
        Text(title, Type.row)
        if (!note.isNullOrEmpty()) Text(note, Type.note)
    }
    end()
}

@Composable
fun ChipIcon(@DrawableRes icon: Int, back: Color) = Box(Modifier.size(34.dp).background(back, CircleShape), Alignment.Center) { Glyph(icon, 18.dp) }

@Composable
fun SongRow(title: String, artist: String, cover: String?, now: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier) = Row(
    modifier.fillMaxWidth().height(48.dp).clip(RoundedCornerShape(12.dp)).clickable(role = Role.Button, onClick = onClick).padding(horizontal = 4.dp),
    Arrangement.spacedBy(9.dp), Alignment.CenterVertically,
) {
    Cover(cover, Art.ROW, Modifier.size(40.dp), RoundedCornerShape(9.dp))
    Column(Modifier.weight(1f)) {
        Text(title, if (now) NowRow else Type.row)
        Text(artist, Type.note)
    }
}

private val NowRow = type(13f, true, Green)

/** Dragging a row to the right adds it to the queue, or takes it off when [remove] is on. */
@Composable
fun SwipeRow(label: String, remove: Boolean, onDone: () -> Unit, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val done by rememberUpdatedState(onDone)
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val limit = with(LocalDensity.current) { 64.dp.toPx() }
    val offset = remember { Animatable(0f) }
    var drag by remember { mutableFloatStateOf(0f) }
    val open by remember { derivedStateOf { offset.value > 0.5f } }
    val ready by remember { derivedStateOf { drag >= limit } }
    Box(
        modifier.fillMaxWidth().semantics { customActions = listOf(CustomAccessibilityAction(label) { done(); true }) }.draggable(
            rememberDraggableState { delta ->
                val before = drag
                drag = (drag + delta).coerceIn(0f, limit * 1.8f)
                if (before < limit && drag >= limit) haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
                scope.launch { offset.snapTo(if (drag <= limit) drag else limit + (drag - limit) * 0.3f) }
            },
            Orientation.Horizontal,
            onDragStopped = {
                val far = drag >= limit
                drag = 0f
                if (far) done()
                scope.launch { offset.animateTo(0f, spring(stiffness = 500f)) }
            },
        ),
    ) {
        if (open) Box(Modifier.matchParentSize(), Alignment.CenterStart) {
            Box(
                Modifier.padding(start = 6.dp).size(36.dp).graphicsLayer {
                    val part = (offset.value / limit).coerceIn(0f, 1f)
                    alpha = part
                    scaleX = 0.6f + part * 0.4f
                    scaleY = scaleX
                }.background(if (ready) Green else Card, CircleShape),
                Alignment.Center,
            ) { Glyph(if (remove) R.drawable.ic_delete_02 else R.drawable.ic_queue_01, 18.dp, if (ready) Night else White) }
        }
        Box(Modifier.graphicsLayer { translationX = offset.value }) { content() }
    }
}

@Composable
fun Message(text: String, action: String? = null, onAction: () -> Unit = { }) = Column(
    Modifier.fillMaxWidth().fillMaxHeight().padding(horizontal = 30.dp), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
) {
    Text(text, type(14f), lines = 4, center = true)
    if (action != null) Box(
        Modifier.height(38.dp).clip(CircleShape).background(Green).clickable(role = Role.Button, onClick = onAction).padding(horizontal = 18.dp), Alignment.Center,
    ) { Text(action, type(13f, true, Night)) }
}
