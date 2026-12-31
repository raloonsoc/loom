package loom.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import loom.Graph
import loom.R
import loom.core.Playlist
import loom.core.Song
import loom.core.songIndex

/** A long list of songs that can be searched. [songs] is null, and [waiting] shown, until they are known. */
@Composable
fun SongsPage(
    graph: Graph, title: String, songs: List<Song>?, empty: String, searchLabel: String, playlist: Playlist? = null,
    waiting: @Composable () -> Unit, buttons: @Composable () -> Unit = {}, head: @Composable () -> Unit,
) {
    val actions = LocalActions.current
    val all = songs.orEmpty()
    val searches = actions.nav.searches
    val place = remember { actions.nav.place }
    val searching = place in searches
    val query = searches[place].orEmpty()
    val index = remember(all, searching) { if (searching) songIndex(all) else null }
    val shown = remember(all, query, index) {
        if (query.isBlank() || index == null) all.withIndex().toList() else index.find(query).map { IndexedValue(it.index, it.item) }
    }
    val state = rememberLazyListState()
    // The best results may be above the ones on screen.
    LaunchedEffect(query) { if (query.isNotBlank()) state.requestScrollToItem(0) }
    // Without this the head would come back out of sight, or leave the first songs so.
    val toTop = { if (state.firstVisibleItemIndex == 0) state.requestScrollToItem(0) }
    val start = {
        searches[place] = ""
        toTop()
    }
    val stop = {
        searches -= place
        toTop()
    }
    BackHandler(searching, stop)
    Column(Modifier.fillMaxSize()) {
        if (searching) SearchField(query, { searches[place] = it }, "Search in $title", onClose = stop) else SongsBar(title, state) {
            IconAction(R.drawable.ic_search_01, searchLabel, onClick = start)
            buttons()
        }
        PullToSearch(!searching && all.isNotEmpty(), start) {
            LazyColumn(Modifier.fillMaxSize(), state, contentPadding = pagePadding()) {
                if (!searching) item("head", "head") { head() }
                when {
                    shown.isNotEmpty() -> itemsIndexed(shown, { _, s -> "${s.value.id}/${s.index}" }, { _, _ -> "song" }) { _, (index, song) ->
                        SongRow(graph, song, playlist = playlist, index = index) { actions.play(all, index, title) }
                    }
                    songs != null -> item { Notice(if (query.isBlank()) empty else "No songs match “$query”.") }
                    else -> item { waiting() }
                }
            }
            FastScroll(state, header = !searching)
        }
    }
}

private val PICTURE = 140.dp

/** The [title] comes to the bar once the picture of the page has gone. Null buttons leave no pill. */
@Composable
fun SongsBar(title: String, list: LazyListState, buttons: (@Composable () -> Unit)?) = Row(
    Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    val end = with(LocalDensity.current) { PICTURE.roundToPx() }
    val passed by remember(list, end) { derivedStateOf { list.passed(end) } }
    val solid = animateFloatAsState(if (passed) 1f else 0f, label = "title")
    RoundAction(R.drawable.ic_arrow_left_01, "Back", onClick = LocalActions.current.nav::back)
    Box(Modifier.weight(1f)) { if (passed) Line(title, BAR_TITLE, modifier = Modifier.graphicsLayer { alpha = solid.value }) }
    if (buttons != null) Pill(buttons = buttons)
}

/** What a list of songs is, beside its [picture], and the buttons to play it. */
@Composable
fun SongsHead(title: String, facts: List<String>, songs: List<Song>, extra: @Composable () -> Unit = {}, picture: @Composable (Modifier, Shape) -> Unit) = Column {
    val actions = LocalActions.current
    val cover = @Composable {
        val shape = RoundedCornerShape(26.dp)
        picture(Modifier.size(PICTURE).shadow(16.dp, shape), shape)
    }
    val room = Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 12.dp, bottom = 20.dp)
    // Very large text goes under the picture.
    if (LocalDensity.current.fontScale >= LARGE_TEXT) Column(room, Arrangement.spacedBy(14.dp)) {
        cover()
        Facts(title, facts)
    } else Row(room, Arrangement.spacedBy(16.dp), Alignment.Bottom) {
        cover()
        Facts(title, facts, Modifier.weight(1f).padding(bottom = 4.dp))
    }
    PlayRow(songs.isNotEmpty(), { actions.play(songs, 0, title) }, { actions.shuffle(songs, title) }, extra = extra)
}

@Composable
private fun Facts(title: String, facts: List<String>, modifier: Modifier = Modifier) = Column(modifier) {
    BasicText(
        title, Modifier.semantics { heading() }, Type.greeting.copy(color = palette.text, lineHeight = 1.18.em), maxLines = 3, overflow = TextOverflow.Ellipsis,
        autoSize = TextAutoSize.StepBased(20.sp, Type.greeting.fontSize, 1.sp),
    )
    Column(Modifier.padding(top = 4.dp)) { facts.forEach { Text(it, style = Type.body, color = palette.muted) } }
}

@Composable
fun PlayRow(ready: Boolean, onPlay: () -> Unit, onOther: () -> Unit, modifier: Modifier = Modifier, other: String = "Shuffle", extra: @Composable () -> Unit = {}) {
    val play = @Composable { room: Modifier -> BigButton("Play", room, R.drawable.ic_play, enabled = ready, side = 12.dp, onClick = onPlay) }
    val rest = @Composable { room: Modifier -> BigButton(other, room, R.drawable.ic_shuffle, filled = false, enabled = ready, side = 12.dp, onClick = onOther) }
    val whole = modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 14.dp)
    // Very large text does not fit side by side.
    if (LocalDensity.current.fontScale >= LARGE_TEXT) Column(whole, Arrangement.spacedBy(10.dp)) {
        play(Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            rest(Modifier.weight(1f))
            extra()
        }
    } else Row(whole, Arrangement.spacedBy(10.dp), Alignment.CenterVertically) {
        play(Modifier.weight(1f))
        rest(Modifier.weight(1f))
        extra()
    }
}
