package loom.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.DownloadKey
import loom.core.ListProgress
import loom.core.Mix
import loom.core.Playlist

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlaylistsScreen(graph: Graph) {
    val actions = LocalActions.current
    val lists by graph.library.playlists.collectAsState()
    val downloads by graph.downloads.current.collectAsState()
    var pulled by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val nav = actions.nav
    val order by graph.library.playlistOrder.collectAsState()
    // What is being arranged, until the finger lets go.
    var draft by remember { mutableStateOf<List<Playlist>?>(null) }
    val suggested by graph.forYou.suggestions.collectAsState()
    val mixes = suggested.mixes.filter { it.songs.isNotEmpty() }
    LaunchedEffect(Unit) { graph.forYou.open() }
    val state = rememberLazyListState()
    val reorder = rememberReorder(state, { key -> lists.data.orEmpty().any { it.id == key } }) { from, to ->
        draft = (draft ?: lists.data.orEmpty()).moved(from, to)
    }
    val keep = { all: List<Playlist> -> graph.library.setOrder(order.copy(custom = all.map { it.id })) }
    BackHandler(nav.arranging) { nav.arranging = false }
    Column(Modifier.fillMaxSize()) {
        TabTitle("Playlists") { RoundAction(R.drawable.ic_add_01, "New playlist") { nav.sheet = Sheet.NameList() } }
        PullToRefreshBox(pulled, {
            scope.launch {
                pulled = true
                graph.library.refresh()
                pulled = false
            }
        }, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize(), state, contentPadding = pagePadding()) {
                if (!nav.arranging) item("made") { MadeForYou(mixes) }
                item("title") {
                    Heading("Your playlists") {
                        if (nav.arranging) BigButton("Done", Modifier.padding(end = 12.dp), small = true) { nav.arranging = false }
                        else if ((lists.data?.size ?: 0) > 1) IconAction(R.drawable.ic_arrow_up_down, "Sort playlists", tint = palette.muted) { nav.sheet = Sheet.Order }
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
                        PlaylistRow(list, downloads.lists[DownloadKey.playlist(list.id)], Modifier.animateItem()) { actions.nav.open(Route.PlaylistPage(list.id, list.name)) }
                    }
                    lists.loading -> item { Busy() }
                    lists.error != null -> item { Failed(lists.error) { scope.launch { graph.library.refresh() } } }
                    else -> item { Notice("No playlists yet.", action = "New playlist") { actions.nav.sheet = Sheet.NameList() } }
                }
            }
        }
    }
}

@Composable
private fun MadeForYou(mixes: List<Mix>) {
    val nav = LocalActions.current.nav
    LazyRow(contentPadding = SIDES, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        item("favorites") { Tile("Favorites", null, Modifier.width(MADE_WIDTH), { nav.open(Route.Favorites) }) { Picture(R.drawable.mix_favorites, it, TILE) } }
        items(mixes, { it.id }) { mix -> Tile(mix.name, null, Modifier.width(MADE_WIDTH), { nav.open(Route.MixPage(mix.id)) }) { MixCover(mix, it, TILE) } }
    }
}

private val MADE_WIDTH = 116.dp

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
        if (progress != null && !progress.complete) "Downloading ${progress.text}"
        else listOfNotNull(count(list.songCount, "song"), clockLong(list.duration).takeIf { list.duration > 0 }).joinToString(" · "),
        modifier, onClick, if (menu) ({ nav.sheet = Sheet.OfPlaylist(list) }) else null, downloaded = progress?.complete == true,
        cover = { Cover(list.coverArt, 56.dp, shape = RoundedCornerShape(10.dp), icon = R.drawable.ic_playlist_01) },
    ) {
        if (menu) IconAction(R.drawable.ic_more_horizontal, "Options for ${list.name}", size = 20.dp, tint = palette.muted) { nav.sheet = Sheet.OfPlaylist(list) }
    }
}

@Composable
fun Failed(error: Throwable?, onRetry: () -> Unit) = Notice(error?.friendly(LocalContext.current) ?: "Something went wrong", action = "Try again", onAction = onRetry)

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
