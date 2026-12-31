package loom.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import loom.R
import loom.core.Ground
import loom.core.accentOf
import loom.core.pageOf
import loom.core.panelOf

/** How much of the picture above its title is left behind little by little. */
private val FADING = 110.dp

/** The page takes the tone of the first of [colors], and an accent from [lights] that can be read on it. */
@Composable
fun TintedPage(colors: List<Int>?, lights: List<Int>? = colors, content: @Composable (State<Color>) -> Unit) {
    val ground = if (palette.dark) Ground.Dark else Ground.Light
    val tint = remember(colors, ground) { pageOf(colors.orEmpty(), ground) }
    val accent = remember(tint, lights, ground) { accentOf(lights.orEmpty(), ground, tint) ?: ground.green }
    val panel = remember(colors, ground) { colors?.let { Color(panelOf(it, ground).color) } }
    val page = animateColorAsState(Color(tint), tween(FADE), label = "page")
    val lit = animateColorAsState(Color(accent), tween(FADE), label = "accent")
    val around = palette
    val own = remember(around, tint, lit, panel) { around.on(Color(tint), lit, panel ?: around.raised) }
    // Also behind the player and the buttons of the system.
    val covered = LocalCovered.current
    DisposableEffect(covered, page) {
        covered.page = page
        onDispose { if (covered.page === page) covered.page = null }
    }
    CompositionLocalProvider(LocalPalette provides own) { content(page) }
}

/** A page that starts with a [picture] from edge to edge. Until its [title] is known, it shows what is [missing]. */
@Composable
fun PicturePage(
    title: String?, picture: String?, missing: @Composable () -> Unit, buttons: @Composable (PanelColors) -> Unit,
    content: @Composable (list: LazyListState, high: Dp, page: State<Color>) -> Unit,
) = TintedPage(rememberCoverColors(picture)) { page ->
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // On its side, a phone would show nothing else.
        val high = minOf(maxWidth, maxHeight * 0.6f)
        val list = rememberLazyListState()
        val end = with(LocalDensity.current) { (high * 0.8f).roundToPx() }
        val passed by remember(end) { derivedStateOf { list.passed(end) } }
        if (title == null) Box(Modifier.statusBarsPadding().padding(top = 56.dp)) { missing() } else content(list, high, page)
        PictureBar(title, picture, passed || title == null, page, buttons)
    }
}

/** Whether the first [end] pixels of the page are gone. */
fun LazyListState.passed(end: Int) = firstVisibleItemIndex > 0 || firstVisibleItemScrollOffset > end

/** The picture from edge to edge, that turns into the page under the title. */
@Composable
fun PictureHead(title: String, facts: AnnotatedString, picture: String?, icon: Int, high: Dp, page: State<Color>) =
    Box(Modifier.fillMaxWidth().heightIn(min = high + 12.dp), Alignment.BottomStart) {
        CoverBox(picture, Modifier.align(Alignment.TopStart).fillMaxWidth().height(high), RectangleShape, icon, large = true, iconSize = 96.dp)
        Column(
            Modifier.statusBarsPadding().padding(top = 56.dp + FADING / 2).fillMaxWidth().drawBehind {
                val above = FADING.toPx()
                val whole = above + size.height
                val edge = above / whole
                val color = page.value
                val fade = Brush.verticalGradient(
                    0f to color.copy(alpha = 0f), edge * 0.55f to color.copy(alpha = 0.4f), edge to color.copy(alpha = 0.84f), edge + (1 - edge) * 0.55f to color,
                    startY = -above, endY = size.height,
                )
                drawRect(fade, Offset(0f, -above), Size(size.width, whole))
            }.padding(start = 20.dp, end = 20.dp, bottom = 12.dp),
        ) {
            Text(title, Modifier.semantics { heading() }, style = Type.greeting, maxLines = 4, overflow = TextOverflow.Ellipsis)
            Text(facts, Modifier.padding(top = 4.dp), style = Type.body, color = palette.muted)
        }
    }

/** Over the picture at first, and over the page once it has [passed]. */
@Composable
private fun PictureBar(title: String?, picture: String?, passed: Boolean, page: State<Color>, buttons: @Composable (PanelColors) -> Unit) {
    val nav = LocalActions.current.nav
    val panel = rememberPanel(picture, Ground.Dark)
    val solid = animateFloatAsState(if (passed) 1f else 0f, label = "bar")
    Row(
        Modifier.fillMaxWidth().drawBehind {
            // The clock has to be read over any picture.
            drawRect(Brush.verticalGradient(listOf(page.value.copy(alpha = 0.6f), page.value.copy(alpha = 0f))))
            drawRect(page.value, alpha = solid.value)
        }.statusBarsPadding().padding(horizontal = 18.dp, vertical = 4.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        RoundAction(R.drawable.ic_arrow_left_01, "Back", tint = ON_COVER, back = panel.color, onClick = nav::back)
        Box(Modifier.weight(1f)) {
            if (passed && title != null) Line(title, BAR_TITLE, modifier = Modifier.graphicsLayer { alpha = solid.value })
        }
        if (title != null) buttons(panel)
    }
}

val BAR_TITLE = Type.item.copy(fontWeight = FontWeight.SemiBold)

/** Several buttons together. */
@Composable
fun Pill(back: Color = palette.raised, edge: Color = palette.edge, buttons: @Composable () -> Unit) =
    Row(Modifier.height(44.dp).background(back, CircleShape).border(1.dp, edge, CircleShape), verticalAlignment = Alignment.CenterVertically) { buttons() }

/** The red of the dark theme: it is always on a dark panel. */
val HEART_ON_COVER = Color(0xFFFF4B5F)
