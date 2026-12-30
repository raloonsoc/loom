package loom.ui

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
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
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.Playlist
import loom.core.Song

/** One song in any list: tap plays, hold opens the menu, swiping right adds it to the queue. */
@Composable
fun SongRow(
    graph: Graph, song: Song, modifier: Modifier = Modifier, subtitle: String? = song.subtitle, number: Int? = null, showCover: Boolean = true,
    playlist: Playlist? = null, index: Int = -1, onPlay: () -> Unit,
) {
    val actions = LocalActions.current
    val queueState = graph.playback.queue.collectAsState()
    val downloadsState = graph.downloads.current.collectAsState()
    val now by remember(song.id) { derivedStateOf { queueState.value.current?.song?.id == song.id } }
    val downloaded by remember(song.id) { derivedStateOf { song.id in downloadsState.value.songs } }
    SwipeToQueue({ actions.addToQueue(listOf(song)) }, modifier) {
        ItemRow(
            song.title, subtitle, onClick = onPlay, onLongClick = { actions.nav.sheet = Sheet.OfSong(song, playlist, index) },
            playing = now, downloaded = downloaded,
            cover = {
                if (showCover) Cover(song.coverArt, 44.dp)
                else Text("${number ?: "·"}", Modifier.width(26.dp), style = Type.digits, color = palette.muted, textAlign = androidx.compose.ui.text.style.TextAlign.Center)
            },
        ) {
            if (now) {
                val playing by graph.playback.playing.collectAsState()
                PlayingBars(playing, Modifier.padding(horizontal = 8.dp))
            } else if (song.duration > 0) Text(clock(song.duration.toLong()), style = Type.digits, color = palette.muted)
            IconAction(R.drawable.ic_more_horizontal, "More options", size = 20.dp, tint = palette.muted) { actions.nav.sheet = Sheet.OfSong(song, playlist, index) }
        }
    }
}

@Composable
fun SwipeToQueue(onAdd: () -> Unit, modifier: Modifier = Modifier, content: @Composable () -> Unit) =
    Swipe("Add to queue", R.drawable.ic_queue_01, palette.accent, palette.surface, toRight = true, onAdd, modifier, content)

/** The row leaves the way it was pushed. [front] is what it is on while it moves. */
@Composable
fun SwipeToRemove(front: Color, onRemove: () -> Unit, modifier: Modifier = Modifier, content: @Composable () -> Unit) =
    Swipe("Remove from queue", R.drawable.ic_add_01, palette.danger, front, toRight = false, onRemove, modifier, content)

@Composable
private fun Swipe(
    label: String, icon: Int, color: Color, front: Color, toRight: Boolean, onDone: () -> Unit, modifier: Modifier, content: @Composable () -> Unit,
) {
    val act by rememberUpdatedState(onDone)
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val limit = with(LocalDensity.current) { 132.dp.toPx() }
    val way = if (toRight) 1 else -1
    // Set directly, not from a coroutine: a late one would stop the row on its way back.
    var offset by remember { mutableFloatStateOf(0f) }
    var width by remember { mutableIntStateOf(0) }
    var settling by remember { mutableStateOf<Job?>(null) }
    var drag by remember { mutableFloatStateOf(0f) }
    val open by remember { derivedStateOf { offset > 0.5f } }
    val p = palette
    Box(
        modifier.fillMaxWidth().clipToBounds().onSizeChanged { width = it.width }
            .semantics { customActions = listOf(CustomAccessibilityAction(label) { act(); true }) }
            .draggable(
                rememberDraggableState { delta ->
                    val before = drag
                    drag = (drag + delta * way).coerceIn(0f, limit * 1.6f)
                    if (before < limit && drag >= limit) haptics.performHapticFeedback(HapticFeedbackType.GestureThresholdActivate)
                    // Past the point where it counts, the row resists.
                    offset = if (drag <= limit) drag else limit + (drag - limit) * 0.3f
                },
                Orientation.Horizontal,
                onDragStarted = { settling?.cancel() },
                onDragStopped = {
                    val done = drag >= limit
                    drag = 0f
                    val leaves = done && !toRight
                    settling = scope.launch {
                        animate(offset, if (leaves) width.toFloat() else 0f, animationSpec = spring(stiffness = 500f)) { value, _ -> offset = value }
                        if (leaves) act()
                    }
                    if (done && !leaves) act()
                },
            ),
    ) {
        if (open) Box(Modifier.matchParentSize().padding(horizontal = 10.dp, vertical = 3.dp), if (toRight) Alignment.CenterStart else Alignment.CenterEnd) {
            Row(
                Modifier.fillMaxHeight().width(with(LocalDensity.current) { (offset.toDp() - 6.dp).coerceAtLeast(0.dp) })
                    .clip(RoundedCornerShape(14.dp)).background(color).padding(horizontal = 14.dp),
                horizontalArrangement = Arrangement.spacedBy(7.dp, if (toRight) Alignment.Start else Alignment.End), verticalAlignment = Alignment.CenterVertically,
            ) {
                Glyph(icon, if (toRight) Modifier else Modifier.rotated45(), size = 20.dp, tint = p.page)
                Text(if (toRight) label else "Remove", style = Type.label, color = p.page, maxLines = 1, softWrap = false)
            }
        }
        Box(
            Modifier.offset { IntOffset(offset.roundToInt() * way, 0) }.then(
                if (open) Modifier.padding(horizontal = 4.dp).background(front, RoundedCornerShape(14.dp)) else Modifier,
            ),
        ) { content() }
    }
}
