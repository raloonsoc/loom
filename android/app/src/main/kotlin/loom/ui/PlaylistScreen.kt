package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import loom.Graph
import loom.R
import loom.core.Playlist
import loom.core.Song
import loom.core.moved
import loom.core.pictures
import loom.data.ListProgress
import loom.data.Loaded

/** A playlist as it is known now. Its songs are null until they are. */
private class Opened(val list: Playlist, val songs: List<Song>?, val pictures: List<String>, val error: Throwable?, val retry: () -> Unit)

@Composable
private fun rememberPlaylist(graph: Graph, id: String, name: String): Opened {
    val summary by graph.library.playlists.collectAsState()
    val info = summary.data?.find { it.id == id }
    var attempt by remember { mutableIntStateOf(0) }
    // Reads again when the server says the playlist is different.
    val loaded by remember(id, attempt, info?.changed, info?.songCount) { graph.library.playlist(id) }.collectAsState(Loaded())
    var last by remember(id) { mutableStateOf<Playlist?>(null) }
    loaded.data?.let { last = it }
    val list = (info ?: last ?: Playlist(id, name)).copy(entry = emptyList())
    val songs = last?.entry
    return Opened(list, songs, remember(list.coverArt, songs) { list.pictures(songs.orEmpty()) }, loaded.error) { attempt++ }
}

@Composable
fun PlaylistScreen(graph: Graph, id: String, name: String) {
    val actions = LocalActions.current
    val opened = rememberPlaylist(graph, id, name)
    val list = opened.list
    val songs = opened.songs
    val downloads by graph.downloads.current.collectAsState()
    val progress = downloads.lists[id]
    val menu = { actions.nav.sheet = Sheet.OfPlaylist(list) }
    LitPage(graph, rememberCoverColors(opened.pictures)) {
        SongsPage(
            graph, list.name, songs, "This playlist is empty.", "Search in this playlist", playlist = list.takeUnless { it.readonly },
            waiting = { if (opened.error != null) Failed(opened.error, opened.retry) else Busy() },
            buttons = {
                if (!list.readonly) IconAction(R.drawable.ic_add_01, "Add songs", onClick = actions::findSongs)
                IconAction(R.drawable.ic_more_horizontal, "Playlist options", onClick = menu)
            },
        ) {
            SongsHead(list.name, factsOf(list, songs, progress), songs.orEmpty(), { Download(progress, { actions.download(list) }, menu) }) { modifier, shape ->
                PlaylistCover(opened.pictures, modifier, shape)
            }
        }
    }
}

/** One picture, or four in a square. */
@Composable
private fun PlaylistCover(pictures: List<String>, modifier: Modifier, shape: Shape) {
    if (pictures.size < 4) return CoverBox(pictures.firstOrNull(), modifier, shape, R.drawable.ic_playlist_01, large = true, iconSize = 56.dp)
    Column(modifier.clip(shape)) {
        pictures.chunked(2).forEach { pair ->
            Row(Modifier.weight(1f)) { pair.forEach { CoverBox(it, Modifier.weight(1f).fillMaxHeight(), RectangleShape) } }
        }
    }
}

@Composable
private fun factsOf(list: Playlist, songs: List<Song>?, progress: ListProgress?): List<String> {
    if (progress != null && !progress.complete) return listOf("Downloading", "${"%,d".format(progress.done)} of ${"%,d".format(progress.total)}")
    val duration = remember(songs, list.duration) { songs.orEmpty().sumOf { it.duration }.takeIf { it > 0 } ?: list.duration }
    return listOf(count(songs?.size ?: list.songCount, "song"), clockLong(duration))
}

@Composable
private fun Download(progress: ListProgress?, onDownload: () -> Unit, onOptions: () -> Unit) = when {
    progress == null -> RoundAction(R.drawable.ic_download, "Download playlist", side = 48.dp, back = palette.veil, edge = Color.Transparent, onClick = onDownload)
    !progress.complete -> Ring(progress.done.toFloat() / progress.total, size = 48.dp, icon = R.drawable.ic_download, label = "Downloading", tint = palette.accent, onClick = onOptions)
    else -> Ring(1f, size = 48.dp, icon = R.drawable.ic_tick_02, label = "Downloaded", tint = palette.accent, onClick = onOptions)
}

/** A song and which of its appearances in the list it is: the same one can be there more than once. */
private data class Place(val song: Song, val nth: Int) {
    val key get() = "${song.id}/$nth"
}

private fun placesOf(songs: List<Song>): List<Place> {
    val seen = HashMap<String, Int>()
    return songs.map { song -> Place(song, seen.merge(song.id, 1, Int::plus) ?: 1) }
}

/** The songs of a playlist without its cover, to move them and take them out. */
@Composable
fun PlaylistEditScreen(graph: Graph, id: String, name: String) {
    val actions = LocalActions.current
    val opened = rememberPlaylist(graph, id, name)
    val list = opened.list
    val places = remember(opened.songs) { opened.songs?.let(::placesOf) }
    // What is being moved, until the finger lets go.
    var draft by remember { mutableStateOf<List<Place>?>(null) }
    val shown = draft ?: places
    val state = rememberLazyListState()
    // The list holds on to its first row: a song that goes back over it would be out of sight.
    DisposableEffect(places) {
        if (!state.canScrollBackward) state.requestScrollToItem(0)
        onDispose { }
    }
    val reorder = rememberReorder(state, { true }) { from, to ->
        draft = (draft ?: places)?.run { moved(indexOfFirst { it.key == from }, indexOfFirst { it.key == to }) }
    }
    LitPage(graph, rememberCoverColors(opened.pictures)) {
        Column(Modifier.fillMaxSize()) {
            EditBar(list.name, actions.nav::back)
            LazyColumn(Modifier.fillMaxSize(), state, contentPadding = pagePadding()) {
                when {
                    shown == null -> item { if (opened.error != null) Failed(opened.error, opened.retry) else Busy() }
                    shown.isEmpty() -> item { Notice("This playlist is empty.") }
                    else -> itemsIndexed(shown, { _, place -> place.key }) { at, place ->
                        ReorderRow(reorder, place.key) {
                            EditRow(place.song, at, shown.size, { actions.moveIn(list, at, it) }, { actions.removeFrom(list, place.song, at) }) {
                                Grip(reorder, place.key, palette.muted, onEnd = {
                                    val from = places?.indexOf(place) ?: -1
                                    val to = draft?.indexOf(place) ?: -1
                                    if (from >= 0 && to >= 0) actions.moveIn(list, from, to)
                                    draft = null
                                }, onCancel = { draft = null })
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun EditBar(title: String, onDone: () -> Unit) = Row(
    Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
) {
    // As wide as the button, for the title to be in the middle.
    Spacer(Modifier.size(48.dp))
    Line(title, BAR_TITLE.copy(textAlign = TextAlign.Center), modifier = Modifier.weight(1f))
    RoundAction(R.drawable.ic_tick_02, "Done", tint = palette.page, back = palette.text, edge = Color.Transparent, onClick = onDone)
}

@Composable
private fun EditRow(song: Song, at: Int, size: Int, onMove: (Int) -> Unit, onRemove: () -> Unit, grip: @Composable () -> Unit) {
    val steps = listOf("Move up" to at - 1, "Move down" to at + 1).filter { it.second in 0..<size }
        .map { (label, to) -> CustomAccessibilityAction(label) { onMove(to); true } }
    ItemRow(
        song.title, song.subtitle, Modifier.semantics { customActions = steps },
        cover = {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Remove("Remove ${song.title}", onRemove)
                Cover(song.coverArt, 44.dp, Modifier.padding(start = 6.dp), icon = song.icon)
            }
        },
    ) { grip() }
}

@Composable
private fun Remove(label: String, onClick: () -> Unit) =
    Box(Modifier.size(44.dp).clip(CircleShape).clickable(role = Role.Button, onClick = onClick).semantics { contentDescription = label }, Alignment.Center) {
        Box(Modifier.size(24.dp).background(palette.danger, CircleShape), Alignment.Center) { Box(Modifier.size(11.dp, 2.5.dp).background(palette.page, CircleShape)) }
    }
