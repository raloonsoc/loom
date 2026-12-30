package loom.ui

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import loom.Graph
import loom.core.PlayQueue
import loom.core.QueueItem
import loom.core.Song

private sealed interface QueueRow {
    val key: Any

    data class Title(val text: String, val manual: Boolean = false) : QueueRow {
        override val key get() = "title/$manual"
    }

    data class Entry(val item: QueueItem) : QueueRow {
        override val key get() = item.uid
    }

    data object Nothing : QueueRow {
        override val key get() = "nothing"
    }
}

private fun rowsOf(queue: PlayQueue): List<QueueRow> {
    val manual = queue.pendingManual
    val next = queue.upcoming
    return buildList {
        if (manual > 0) add(QueueRow.Title("Next in queue", manual = true))
        next.take(manual).forEach { add(QueueRow.Entry(it)) }
        if (next.size > manual) add(QueueRow.Title(queue.source?.let { "Next from $it" } ?: "Up next"))
        next.drop(manual).forEach { add(QueueRow.Entry(it)) }
        if (next.isEmpty()) add(QueueRow.Nothing)
    }
}

/** What plays and what follows. [front] is what a song is on while it is taken away. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun QueuePage(graph: Graph, front: Color) {
    val actions = LocalActions.current
    val playback = graph.playback
    val queue by playback.queue.collectAsState()
    val downloads by graph.downloads.current.collectAsState()
    // While a row is being dragged the list on screen changes first and the queue at the end.
    var draft by remember { mutableStateOf<PlayQueue?>(null) }
    val shown = draft ?: queue
    val rows = remember(shown) { rowsOf(shown) }
    val list = rememberLazyListState()
    val reorder = rememberReorder(list, { it is Long }) { from, to -> draft = (draft ?: queue).move(from as Long, to as Long) }
    LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(bottom = 16.dp)) {
        item("now") {
            Column {
                Title("Now playing")
                shown.current?.song?.let { NowPlaying(graph, it, it.id in downloads.songs) }
            }
        }
        items(rows, { it.key }, { it::class }) { row ->
            when (row) {
                is QueueRow.Title -> Title(row.text) {
                    if (row.manual) Text(
                        "Clear", Modifier.clip(RoundedCornerShape(8.dp)).clickable(role = Role.Button) { actions.changeQueue("Queue cleared") { it.clearManual() } }.padding(horizontal = 10.dp, vertical = 8.dp),
                        style = Type.button,
                    )
                }
                QueueRow.Nothing -> Notice("Nothing after this song.")
                is QueueRow.Entry -> {
                    val item = row.item
                    ReorderRow(reorder, item.uid) {
                        SwipeToRemove(front, { actions.changeQueue("Removed from queue") { it.remove(item.uid) } }) {
                            QueueLine(
                                item.song, item.song.id in downloads.songs, FontWeight.Medium,
                                Modifier.padding(horizontal = 20.dp).clip(RoundedCornerShape(22.dp))
                                    .combinedClickable(onLongClick = { actions.nav.sheet = Sheet.OfSong(item.song) }) { playback.jumpTo(item.uid) },
                            ) {
                                if (item.song.duration > 0) Text(clock(item.song.duration.toLong()), style = Type.digits, color = soft())
                                Grip(
                                    reorder, item.uid, soft(), onStart = { draft = playback.queue.value },
                                    onEnd = {
                                        // Dropped if a song ended meanwhile: the order was for the old queue.
                                        val order = draft
                                        if (order != null) playback.edit { live -> if (live.current?.uid == order.current?.uid) order else live }
                                        draft = null
                                    },
                                    onCancel = { draft = null },
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun Title(text: String, trailing: @Composable () -> Unit = {}) = Row(
    Modifier.fillMaxWidth().padding(start = 20.dp, end = 12.dp, top = 14.dp).heightIn(min = 34.dp), verticalAlignment = Alignment.CenterVertically,
) {
    Line(text, Type.button, soft(), Modifier.weight(1f).semantics { heading() })
    trailing()
}

@Composable
private fun NowPlaying(graph: Graph, song: Song, downloaded: Boolean) {
    val playing by graph.playback.playing.collectAsState()
    val shape = RoundedCornerShape(22.dp)
    val accent = palette.accent
    QueueLine(
        song, downloaded, FontWeight.SemiBold,
        Modifier.padding(horizontal = 20.dp).background(accent.copy(alpha = 0.15f), shape).border(1.dp, accent.copy(alpha = 0.4f), shape),
    ) { PlayingBars(playing, Modifier.padding(horizontal = 12.dp)) }
}

@Composable
private fun QueueLine(
    song: Song, downloaded: Boolean, weight: FontWeight, modifier: Modifier, trailing: @Composable RowScope.() -> Unit,
) = Row(
    modifier.fillMaxWidth().heightIn(min = 62.dp).padding(start = 9.dp, top = 8.dp, bottom = 8.dp),
    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
) {
    Cover(song.coverArt, 46.dp, shape = RoundedCornerShape(13.dp), icon = song.icon)
    Column(Modifier.weight(1f)) {
        Line(song.title, Type.item.copy(fontWeight = weight))
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (downloaded) DownloadedMark(Modifier.padding(end = 6.dp))
            Line(song.subtitle, Type.small, soft())
        }
    }
    trailing()
}
