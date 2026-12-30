package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** How much of the bottom of every page the player and the tabs cover. */
@Stable
class Covered {
    var height by mutableStateOf(0.dp)
    /** The color of the page, if it has its own. */
    var page by mutableStateOf<State<Color>?>(null)
}

val LocalCovered = staticCompositionLocalOf { Covered() }

/** How far above the player the page starts to fade, and so what is left free after the last row. */
private val FREE = 24.dp

/** Lets the end of a page be scrolled out from under the bars. They are read while measuring: when they change, nothing is composed again. */
@Composable
fun pagePadding(side: Dp = 0.dp, top: Dp = 0.dp, free: Dp = FREE): PaddingValues {
    val covered = LocalCovered.current
    return remember(covered, side, top, free) {
        object : PaddingValues {
            override fun calculateLeftPadding(layoutDirection: LayoutDirection) = side
            override fun calculateRightPadding(layoutDirection: LayoutDirection) = side
            override fun calculateTopPadding() = top
            override fun calculateBottomPadding() = covered.height + free
        }
    }
}

/** The [bars] over the bottom of the [page]. They are measured first, so the page never sees an old height. */
@Composable
fun UnderBars(covered: Covered, modifier: Modifier, page: @Composable () -> Unit, bars: @Composable () -> Unit) =
    Layout({ Box { page() }; Column { bars() } }, modifier) { (page, bars), room ->
        val over = bars.measure(room.copy(minHeight = 0))
        covered.height = over.height.toDp()
        val under = page.measure(room)
        layout(room.maxWidth, room.maxHeight) {
            under.place(0, 0)
            over.place(0, room.maxHeight - over.height)
        }
    }

/** On its side, a phone may have the buttons of the system at the right or the left. */
@Composable
fun Modifier.besideButtons() = windowInsetsPadding(WindowInsets.navigationBars.only(WindowInsetsSides.Horizontal))

/** What passes behind fades into the page. */
@Composable
fun Modifier.fadeBehind(): Modifier {
    val covered = LocalCovered.current
    val plain = palette.page
    return drawBehind {
        val page = covered.page?.value ?: plain
        val above = FREE.toPx()
        val fade = Brush.verticalGradient(0f to page.copy(alpha = 0f), 0.6f to page, startY = -above, endY = size.height)
        drawRect(fade, Offset(0f, -above), Size(size.width, size.height + above))
    }
}

@Composable
fun Tabs(nav: Nav) = Row(
    // Touches between two tabs must not reach the page underneath.
    Modifier.fillMaxWidth().background(palette.surface).pointerInput(Unit) { }.navigationBarsPadding().padding(start = 8.dp, top = 5.dp, end = 8.dp),
) {
    Tab.entries.forEach { tab ->
        val on = nav.tab == tab
        val color = if (on) palette.text else palette.muted
        Column(
            Modifier.weight(1f).clip(RoundedCornerShape(20.dp)).clickable(role = Role.Tab) { nav.select(tab) }
                .semantics { selected = on }.heightIn(min = 58.dp).padding(vertical = 4.dp),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp),
        ) {
            Box(
                Modifier.size(60.dp, 32.dp).background(if (on) palette.veilStrong else Color.Transparent, RoundedCornerShape(16.dp)),
                contentAlignment = Alignment.Center,
            ) { Glyph(tab.icon, tint = color) }
            // Large text shrinks before it is cut.
            BasicText(
                tab.label, style = Type.label.copy(color = color), maxLines = 1, softWrap = false,
                autoSize = TextAutoSize.StepBased(8.sp, Type.label.fontSize, 0.25.sp),
            )
        }
    }
}
