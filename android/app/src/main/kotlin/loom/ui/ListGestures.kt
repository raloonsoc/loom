package loom.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import loom.R

/** Pulling a list down when it is already at the top, and letting go, opens its search. */
@Composable
fun PullToSearch(enabled: Boolean, onSearch: () -> Unit, content: @Composable BoxScope.() -> Unit) {
    val on by rememberUpdatedState(enabled)
    val search by rememberUpdatedState(onSearch)
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val limit = with(LocalDensity.current) { 72.dp.toPx() }
    var pull by remember { mutableFloatStateOf(0f) }
    var drag by remember { mutableFloatStateOf(0f) }
    val connection = remember(limit) {
        object : NestedScrollConnection {
            // A drag that brings the list back to the top must not open it by accident.
            private var scrolled = false
            private var settling: Job? = null

            private fun move(to: Float) {
                if (drag < limit && to >= limit) haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
                drag = to
                settling?.cancel()
                pull = if (to <= limit) to else limit + (to - limit) * 0.3f
            }

            override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
                if (drag <= 0f || available.y >= 0f || source != NestedScrollSource.UserInput) return Offset.Zero
                val used = available.y.coerceAtLeast(-drag)
                move(drag + used)
                return Offset(0f, used)
            }

            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (source != NestedScrollSource.UserInput) return Offset.Zero
                if (consumed.y != 0f) scrolled = true
                if (!on || scrolled || available.y <= 0f) return Offset.Zero
                // Half the speed of the finger, so it feels like pulling something.
                move(drag + available.y / 2)
                return Offset(0f, available.y)
            }

            override suspend fun onPreFling(available: Velocity): Velocity {
                scrolled = false
                if (drag <= 0f) return Velocity.Zero
                val open = drag >= limit
                drag = 0f
                if (open) {
                    pull = 0f
                    search()
                } else settling = scope.launch { animate(pull, 0f) { value, _ -> pull = value } }
                return available
            }
        }
    }
    val ready by remember(limit) { derivedStateOf { drag >= limit } }
    val shown by remember { derivedStateOf { pull > 0.5f } }
    Box(Modifier.fillMaxSize().clipToBounds().nestedScroll(connection)) {
        if (shown) {
            val tint by animateColorAsState(if (ready) palette.accent else palette.muted, label = "hint")
            Row(
                Modifier.fillMaxWidth().height(48.dp).graphicsLayer {
                    alpha = (pull / limit).coerceIn(0f, 1f)
                    translationY = (pull - size.height) / 2
                },
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
            ) {
                Glyph(R.drawable.ic_search_01, size = 18.dp, tint = tint)
                Text(if (ready) "Release to search" else "Pull to search", style = Type.small, color = tint)
            }
        }
        Box(Modifier.fillMaxSize().graphicsLayer { translationY = pull }, content = content)
    }
}

/**
 * A handle on the right edge that shows while the list moves and can be dragged anywhere in it.
 * Rows must be about the same height; [header] says whether the first item is something else.
 */
@Composable
fun BoxScope.FastScroll(state: LazyListState, header: Boolean) {
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val handle = with(density) { 52.dp.toPx() }
    val head = remember { mutableFloatStateOf(with(density) { 340.dp.toPx() }) }
    var dragged by remember { mutableStateOf<Float?>(null) }
    val lead = if (header) 1 else 0

    val metrics by remember(state, header) {
        derivedStateOf {
            val info = state.layoutInfo
            val row = info.visibleItemsInfo.lastOrNull { it.index >= lead }?.size?.toFloat() ?: return@derivedStateOf null
            val top = if (header) info.visibleItemsInfo.firstOrNull { it.index == 0 }?.size?.toFloat() ?: head.floatValue else 0f
            val height = (info.viewportEndOffset - info.viewportStartOffset).toFloat()
            val range = top + (info.totalItemsCount - lead) * row + info.afterContentPadding - height
            // Short lists are quicker to scroll by hand.
            if (row <= 0f || range < height * 2) null else Metrics(row, top, height, range, info.afterContentPadding)
        }
    }
    LaunchedEffect(metrics?.top) { metrics?.let { head.floatValue = it.top } }

    var visible by remember { mutableStateOf(false) }
    val moving = state.isScrollInProgress || dragged != null
    LaunchedEffect(moving) {
        if (moving) visible = true
        else {
            delay(1500)
            visible = false
        }
    }
    val alpha by animateFloatAsState(if (visible) 1f else 0f, tween(180), label = "handle")
    val now = metrics
    if (now == null || alpha == 0f) return

    val thick by animateFloatAsState(if (dragged != null) 8f else 5f, label = "thickness")
    val track = now.height - now.end - handle
    fun at(): Float = dragged ?: run {
        val first = state.firstVisibleItemIndex
        val above = if (first < lead) 0f else now.top + (first - lead) * now.row
        ((above + state.firstVisibleItemScrollOffset) / now.range).coerceIn(0f, 1f)
    }
    Box(
        Modifier.align(Alignment.TopEnd).offset { IntOffset(0, (at() * track).roundToInt()) }
            .width(30.dp).height(52.dp).graphicsLayer { this.alpha = alpha }.systemGestureExclusion()
            .semantics { contentDescription = "Scroll handle" }
            .draggable(
                rememberDraggableState { delta ->
                    val to = ((dragged ?: at()) + delta / track).coerceIn(0f, 1f)
                    dragged = to
                    val y = to * now.range
                    when {
                        to >= 1f -> state.requestScrollToItem(state.layoutInfo.totalItemsCount - 1)
                        y < now.top -> state.requestScrollToItem(0, y.roundToInt())
                        else -> {
                            val rows = (y - now.top) / now.row
                            state.requestScrollToItem(lead + rows.toInt(), ((rows - rows.toInt()) * now.row).roundToInt())
                        }
                    }
                },
                Orientation.Vertical, startDragImmediately = true,
                onDragStarted = {
                    dragged = at()
                    haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
                },
                onDragStopped = { dragged = null },
            ),
        contentAlignment = Alignment.CenterEnd,
    ) {
        Box(Modifier.padding(end = 4.dp).width(thick.dp).fillMaxHeight().background(if (dragged != null) palette.accent else palette.muted, CircleShape))
    }
}

private data class Metrics(val row: Float, val top: Float, val height: Float, val range: Float, val end: Int)
