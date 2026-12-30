package loom.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

/** The name of a tab, with its actions. */
@Composable
fun TabTitle(text: String, actions: @Composable () -> Unit = {}) = Row(
    Modifier.fillMaxWidth().padding(start = 20.dp, top = 6.dp, end = 18.dp, bottom = 6.dp).heightIn(min = 48.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically,
) {
    Text(text, Modifier.weight(1f).semantics { heading() }, style = Type.greeting)
    actions()
}

/** The [title] leaves with what is under it, and the [tabs] stay. It comes back for each [key]. */
@Composable
fun UnderTitle(key: Any, modifier: Modifier = Modifier, title: @Composable () -> Unit, tabs: @Composable () -> Unit, page: @Composable () -> Unit) {
    val scroll = rememberSaveable(key, saver = TitleScroll.Saver) { TitleScroll() }
    Layout({ Box { title() }; Column { tabs() }; Box(Modifier.nestedScroll(scroll)) { page() } }, modifier.clipToBounds()) { (title, tabs, page), room ->
        val free = room.copy(minHeight = 0)
        val name = title.measure(free)
        val fixed = tabs.measure(free)
        scroll.most = name.height
        val top = name.height - scroll.away.roundToInt().coerceIn(0, name.height)
        val rest = page.measure(room.copy(minHeight = 0, maxHeight = (room.maxHeight - top - fixed.height).coerceAtLeast(0)))
        layout(room.maxWidth, room.maxHeight) {
            rest.place(0, top + fixed.height)
            name.place(0, top - name.height)
            fixed.place(0, top)
        }
    }
}

/** Takes the title away before the page moves, and brings it back when the page is at its start. */
private class TitleScroll(at: Float = 0f) : NestedScrollConnection {
    var away by mutableFloatStateOf(at)
        private set
    var most = 0

    override fun onPreScroll(available: Offset, source: NestedScrollSource) = if (available.y < 0) move(available.y) else Offset.Zero

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource) = if (available.y > 0) move(available.y) else Offset.Zero

    private fun move(by: Float): Offset {
        val before = away.coerceIn(0f, most.toFloat())
        away = (before - by).coerceIn(0f, most.toFloat())
        return Offset(0f, before - away)
    }

    companion object {
        val Saver = androidx.compose.runtime.saveable.Saver<TitleScroll, Float>({ it.away }, { TitleScroll(it) })
    }
}
