package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyItemScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.delay
import loom.R

/** Dragging rows of a lazy list by a handle. Rows are known by their key. */
class Reorder(private val list: LazyListState, private val canSwap: (Any) -> Boolean, private val onMove: (Any, Any) -> Unit) {
    var dragged by mutableStateOf<Any?>(null)
        private set
    var shift by mutableFloatStateOf(0f)
        private set

    fun start(key: Any) {
        shift = 0f
        dragged = key
    }

    fun stop() {
        dragged = null
    }

    fun drag(by: Float) {
        shift += by
        settle()
    }

    private fun settle() {
        val key = dragged ?: return
        val rows = list.layoutInfo.visibleItemsInfo
        val mine = rows.find { it.key == key } ?: return
        val center = mine.offset + shift + mine.size / 2
        val over = rows.find { it.key != key && canSwap(it.key) && center > it.offset && center < it.offset + it.size } ?: return
        // The list holds on to its first row, and would scroll away with it if that row moved.
        if (list.firstVisibleItemIndex in listOf(mine.index, over.index)) {
            list.requestScrollToItem(list.firstVisibleItemIndex, list.firstVisibleItemScrollOffset)
        }
        onMove(key, over.key)
        shift += mine.offset - over.offset
    }

    /** Near an edge the list scrolls under the finger. */
    suspend fun scrollAtEdges() {
        while (true) {
            val mine = list.layoutInfo.visibleItemsInfo.find { it.key == dragged }
            if (mine != null) {
                val top = mine.offset + shift
                val by = when {
                    top < mine.size / 2 -> -14f
                    top + mine.size * 1.5f > list.layoutInfo.run { viewportEndOffset - afterContentPadding } -> 14f
                    else -> 0f
                }
                if (by != 0f) {
                    shift += list.scrollBy(by)
                    settle()
                }
            }
            delay(16)
        }
    }
}

@Composable
fun rememberReorder(list: LazyListState, canSwap: (Any) -> Boolean, onMove: (Any, Any) -> Unit): Reorder {
    val move by rememberUpdatedState(onMove)
    val reorder = remember(list) { Reorder(list, canSwap) { from, to -> move(from, to) } }
    LaunchedEffect(reorder.dragged) { if (reorder.dragged != null) reorder.scrollAtEdges() }
    return reorder
}

@Composable
fun LazyItemScope.ReorderRow(reorder: Reorder, key: Any, content: @Composable () -> Unit) = Box(
    if (reorder.dragged == key) Modifier.zIndex(1f).graphicsLayer { translationY = reorder.shift }.padding(horizontal = 4.dp).background(palette.raised, RoundedCornerShape(14.dp))
    else Modifier.animateItem(),
) { content() }

@Composable
fun Grip(reorder: Reorder, key: Any, tint: Color, onStart: () -> Unit = {}, onEnd: () -> Unit, onCancel: () -> Unit) {
    val haptics = LocalHapticFeedback.current
    val start by rememberUpdatedState(onStart)
    val end by rememberUpdatedState(onEnd)
    val cancel by rememberUpdatedState(onCancel)
    Box(
        Modifier.size(44.dp).pointerInput(key) {
            detectVerticalDragGestures(
                onDragStart = {
                    haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
                    start()
                    reorder.start(key)
                },
                onDragEnd = {
                    end()
                    reorder.stop()
                },
                onDragCancel = {
                    cancel()
                    reorder.stop()
                },
            ) { change, amount ->
                change.consume()
                reorder.drag(amount)
            }
        },
        contentAlignment = Alignment.Center,
    ) { Glyph(R.drawable.ic_grip, size = 20.dp, tint = tint, label = "Drag to reorder") }
}
