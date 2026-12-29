package bloom.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import bloom.Graph
import bloom.R
import bloom.core.Playlist
import bloom.core.songIndex
import bloom.core.Song
import bloom.data.ListProgress
import bloom.data.Loaded
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlaylistsScreen(graph: Graph) {
    val actions = LocalActions.current
    val lists by graph.library.playlists.collectAsState()
    val downloads by graph.downloads.current.collectAsState()
    val remote by graph.playback.remote.collectAsState()
    val parked by graph.playback.parked.collectAsState()
    var pulled by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val nav = actions.nav
    val order by graph.library.playlistOrder.collectAsState()
    // What is being arranged, until the finger lets go.
    var draft by remember { mutableStateOf<List<Playlist>?>(null) }
    val state = rememberLazyListState()
    val reorder = rememberReorder(state, { key -> lists.data.orEmpty().any { it.id == key } }) { from, to ->
        draft = (draft ?: lists.data.orEmpty()).moved(from, to)
    }
    val keep = { all: List<Playlist> -> graph.library.setOrder(order.copy(custom = all.map { it.id })) }
    BackHandler(nav.arranging) { nav.arranging = false }
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Glyph(R.drawable.ic_logo, size = 26.dp, tint = Pink)
            Text("Bloom", Modifier.weight(1f).padding(start = 8.dp), style = Type.button.copy(fontSize = Type.body.fontSize))
            IconAction(R.drawable.ic_add_01, "New playlist") { actions.nav.sheet = Sheet.NameList() }
            IconAction(R.drawable.ic_settings_02, "Settings") { actions.nav.open(Route.Settings) }
        }
        PullToRefreshBox(pulled, {
            scope.launch {
                pulled = true
                graph.library.refresh()
                pulled = false
            }
        }, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize(), state, contentPadding = PaddingValues(bottom = 12.dp)) {
                item("title") {
                    Row(Modifier.padding(start = 20.dp, end = 8.dp, bottom = 6.dp).heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("Playlists", Modifier.weight(1f), style = Type.title)
                        if (nav.arranging) BigButton("Done", Modifier.padding(end = 12.dp), small = true) { nav.arranging = false }
                        else if ((lists.data?.size ?: 0) > 1) IconAction(R.drawable.ic_arrow_up_down, "Sort playlists", tint = palette.muted) { nav.sheet = Sheet.Order }
                    }
                }
                remote?.let { queue ->
                    item("remote") {
                        val song = queue.entry[queue.currentIndex]
                        QueueCard(
                            "From ${queue.changedBy?.replaceFirstChar(Char::uppercase)}", song,
                            "Continue", graph.playback::continueRemote, graph.playback::dismissRemote, Modifier.animateItem(),
                        )
                    }
                }
                parked?.let { saved ->
                    val song = saved.queue.current?.song ?: return@let
                    item("parked") {
                        QueueCard("Your queue on this phone", song, "Return", graph.playback::returnToParked, graph.playback::dismissParked, Modifier.animateItem())
                    }
                }
                val data = draft ?: lists.data
                when {
                    nav.arranging && !data.isNullOrEmpty() -> items(data, { it.id }, { "arranged" }) { list ->
                        ReorderRow(reorder, list.id) {
                            val at = data.indexOf(list)
                            val steps = listOf("Move up" to at - 1, "Move down" to at + 1).filter { it.second in data.indices }.map { (label, to) ->
                                CustomAccessibilityAction(label) { keep(data.moved(list.id, data[to].id)); true }
                            }
                            ItemRow(
                                list.name, count(list.songCount, "song"), Modifier.semantics { customActions = steps },
                                cover = { Cover(list.coverArt, 56.dp, shape = RoundedCornerShape(10.dp), icon = R.drawable.ic_playlist_01) },
                            ) {
                                Grip(reorder, list.id, palette.muted, onEnd = {
                                    draft?.let(keep)
                                    draft = null
                                }, onCancel = { draft = null })
                            }
                        }
                    }
                    !data.isNullOrEmpty() -> items(data, { it.id }, { "list" }) { list ->
                        PlaylistRow(list, downloads.lists[list.id], Modifier.animateItem()) { actions.nav.open(Route.PlaylistPage(list.id, list.name)) }
                    }
                    lists.loading -> item { Busy() }
                    lists.error != null -> item { Failed(lists.error) { scope.launch { graph.library.refresh() } } }
                    else -> item { Notice("No playlists yet.", action = "New playlist") { actions.nav.sheet = Sheet.NameList() } }
                }
            }
        }
    }
}

private fun List<Playlist>.moved(from: Any, to: Any): List<Playlist> {
    val item = find { it.id == from } ?: return this
    val at = indexOfFirst { it.id == to }
    return if (at < 0) this else (this - item).toMutableList().apply { add(at, item) }
}

@Composable
fun PlaylistRow(list: Playlist, progress: ListProgress?, modifier: Modifier = Modifier, menu: Boolean = true, onClick: () -> Unit) {
    val nav = LocalActions.current.nav
    ItemRow(
        list.name,
        if (progress != null && !progress.complete) "Downloading ${"%,d".format(progress.done)} of ${"%,d".format(progress.total)}" else count(list.songCount, "song"),
        modifier, onClick, if (menu) ({ nav.sheet = Sheet.OfPlaylist(list) }) else null, downloaded = progress?.complete == true,
        cover = { Cover(list.coverArt, 56.dp, shape = RoundedCornerShape(10.dp), icon = R.drawable.ic_playlist_01) },
    ) {
        if (menu) IconAction(R.drawable.ic_more_horizontal, "Options for ${list.name}", size = 20.dp, tint = palette.muted) { nav.sheet = Sheet.OfPlaylist(list) }
    }
}

@Composable
private fun QueueCard(from: String, song: Song, action: String, onAccept: () -> Unit, onDismiss: () -> Unit, modifier: Modifier) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier.fillMaxWidth().padding(start = 14.dp, end = 14.dp, bottom = 10.dp).background(palette.surface, shape).border(1.dp, palette.border, shape)
            .padding(start = 10.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Cover(song.coverArt, 44.dp)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Line(from, Type.small, palette.muted)
            Line(song.title)
            Line(song.subtitle, Type.small, palette.muted)
        }
        BigButton(action, small = true, onClick = onAccept)
        Box(Modifier) { IconAction(R.drawable.ic_add_01, "Dismiss", Modifier.rotated45(), size = 18.dp, tint = palette.muted, onClick = onDismiss) }
    }
}

@Composable
fun Failed(error: Throwable?, onRetry: () -> Unit) = Notice(error?.friendly(LocalContext.current) ?: "Something went wrong", action = "Try again", onAction = onRetry)

@Composable
fun PlaylistScreen(graph: Graph, id: String, name: String) {
    val actions = LocalActions.current
    val nav = actions.nav
    val summary by graph.library.playlists.collectAsState()
    val info = summary.data?.find { it.id == id }
    var attempt by remember { mutableStateOf(0) }
    // Reads again when the server says the playlist is different.
    val loaded by remember(id, attempt, info?.changed, info?.songCount) { graph.library.playlist(id) }.collectAsState(Loaded())
    var last by remember(id) { mutableStateOf<Playlist?>(null) }
    loaded.data?.let { last = it }
    val downloads by graph.downloads.current.collectAsState()
    val progress = downloads.lists[id]
    val list = last ?: info ?: Playlist(id, name)
    val title = info?.name ?: list.name
    val songs = last?.entry
    val totalDuration = remember(songs, list.duration) { songs.orEmpty().sumOf { it.duration }.takeIf { it > 0 } ?: list.duration }
    val menu = Sheet.OfPlaylist((info ?: list).copy(entry = emptyList()))
    SongsPage(
        graph, title, songs, "This playlist is empty.", "Search in this playlist", playlist = list.copy(name = title, entry = emptyList()),
        waiting = { if (loaded.error != null) Failed(loaded.error) { attempt++ } else Busy() },
        buttons = { IconAction(R.drawable.ic_more_horizontal, "Playlist options") { nav.sheet = menu } },
    ) {
        Head(
            info?.coverArt ?: list.coverArt, title,
            if (progress != null && !progress.complete) "Downloading ${"%,d".format(progress.done)} of ${"%,d".format(progress.total)}"
            else listOf(count(songs?.size ?: list.songCount, "song"), clockLong(totalDuration)).joinToString(" · "),
            R.drawable.ic_playlist_01, !songs.isNullOrEmpty(),
            onPlay = { actions.play(songs.orEmpty(), 0, title) }, onShuffle = { actions.shuffle(songs.orEmpty(), title) },
        ) {
            when {
                progress == null -> Ring(0f, icon = R.drawable.ic_download, label = "Download playlist") { actions.download(list.copy(name = title)) }
                !progress.complete -> Ring(progress.done.toFloat() / progress.total, icon = R.drawable.ic_download, label = "Downloading", tint = palette.accent) { nav.sheet = menu }
                else -> Ring(1f, icon = R.drawable.ic_tick_02, label = "Downloaded", tint = palette.accent) { nav.sheet = menu }
            }
        }
    }
}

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
    val stop = {
        searches -= place
        // Otherwise the cover comes back above what is on screen, out of sight.
        if (state.firstVisibleItemIndex == 0) state.requestScrollToItem(0)
    }
    BackHandler(searching, stop)
    Column(Modifier.fillMaxSize()) {
        if (searching) SearchField(query, { searches[place] = it }, "Search in $title", onClose = stop) else TopBar(actions.nav::back) {
            IconAction(R.drawable.ic_search_01, searchLabel) { searches[place] = "" }
            buttons()
        }
        PullToSearch(!searching && all.isNotEmpty(), { searches[place] = "" }) {
            LazyColumn(Modifier.fillMaxSize(), state, contentPadding = PaddingValues(bottom = 12.dp)) {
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

/** Cover, name and the play buttons, common to playlists and albums. */
@Composable
fun Head(
    cover: String?, title: String, subtitle: String, icon: Int, ready: Boolean,
    onPlay: () -> Unit, onShuffle: () -> Unit, picture: (@Composable () -> Unit)? = null, extra: @Composable () -> Unit,
) = Column(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 14.dp), horizontalAlignment = Alignment.CenterHorizontally) {
    if (picture != null) picture() else Cover(cover, 168.dp, shape = RoundedCornerShape(16.dp), icon = icon, large = true)
    Text(title, Modifier.padding(top = 14.dp), style = Type.heading, textAlign = TextAlign.Center)
    Text(subtitle, style = Type.small, color = palette.muted, textAlign = TextAlign.Center)
    Row(Modifier.fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
        BigButton("Play", Modifier.weight(1f), R.drawable.ic_play, enabled = ready, onClick = onPlay)
        BigButton("Shuffle", Modifier.weight(1f), R.drawable.ic_shuffle, filled = false, enabled = ready, onClick = onShuffle)
        extra()
    }
}

@Composable
fun TopBar(onBack: () -> Unit, title: String? = null, actions: @Composable () -> Unit = {}) =
    Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        IconAction(R.drawable.ic_arrow_left_01, "Back", onClick = onBack)
        Box(Modifier.weight(1f)) { if (title != null) Line(title, Type.item) }
        actions()
    }

fun clockLong(seconds: Int): String {
    val minutes = seconds / 60
    return if (minutes >= 60) "${minutes / 60} h ${minutes % 60} min" else "$minutes min"
}
