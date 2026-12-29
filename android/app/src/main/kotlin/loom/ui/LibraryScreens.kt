package loom.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.AlbumList

@Composable
fun LibraryScreen() {
    val nav = LocalActions.current.nav
    Column(Modifier.fillMaxSize()) {
        AppBar()
        Text("Library", Modifier.padding(start = 20.dp, top = 8.dp, bottom = 10.dp), style = Type.title)
        LazyColumn(Modifier.fillMaxSize()) {
            item { Entry(R.drawable.ic_disc_3, "Albums") { nav.open(Route.Albums(AlbumList.Name)) } }
            item { Entry(R.drawable.ic_favourite, "Favorites") { nav.open(Route.Favorites) } }
        }
    }
}

@Composable
private fun Entry(icon: Int, name: String, onClick: () -> Unit) =
    ItemRow(name, null, onClick = onClick, cover = { Glyph(icon, Modifier.padding(horizontal = 6.dp), size = 24.dp, tint = palette.muted) })

private val SORTS = listOf(AlbumList.Name to "A–Z", AlbumList.Added to "Newest", AlbumList.MostPlayed to "Most played")

@Composable
fun AlbumsScreen(graph: Graph, first: AlbumList) {
    val nav = LocalActions.current.nav
    var list by rememberSaveable { mutableStateOf(first) }
    val feed = remember(list) { graph.library.feed(list) }
    val albums by feed.albums.collectAsState()
    val scope = rememberCoroutineScope()
    Column(Modifier.fillMaxSize()) {
        TopBar(nav::back)
        Text("Albums", Modifier.padding(start = 20.dp, bottom = 10.dp), style = Type.title)
        Segments(SORTS.map { it.second }, SORTS.indexOfFirst { it.first == list }, Modifier.padding(horizontal = 20.dp)) { list = SORTS[it].first }
        val all = albums.data
        LaunchedEffect(feed) { feed.open() }
        when {
            all.isNullOrEmpty() -> if (albums.loading) Busy() else if (albums.error != null) Failed(albums.error) { scope.launch { feed.open() } } else Notice("No albums yet.")
            else -> key(list) {
                val state = rememberLazyGridState()
                val nearEnd by remember { derivedStateOf { state.layoutInfo.run { (visibleItemsInfo.lastOrNull()?.index ?: 0) >= totalItemsCount - AHEAD } } }
                LaunchedEffect(nearEnd, all) { if (nearEnd) feed.more() }
                AlbumGrid(all, state = state)
            }
        }
    }
}

/** How many albums before the end the next ones are asked for. */
private const val AHEAD = 30
