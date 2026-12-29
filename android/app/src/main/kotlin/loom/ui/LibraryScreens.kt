package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.AlbumList
import loom.core.AlbumSource
import loom.core.LibrarySection
import loom.core.decades
import loom.data.Loaded

private class Look(val icon: Int, val route: Route)

private val LibrarySection.look get() = when (this) {
    LibrarySection.Albums -> Look(R.drawable.ic_disc_3, Route.Albums(AlbumSource.Sorted(AlbumList.Name)))
    LibrarySection.Artists -> Look(R.drawable.ic_user_02, Route.Artists)
    LibrarySection.Genres -> Look(R.drawable.ic_music_note_01, Route.Genres)
    LibrarySection.Years -> Look(R.drawable.ic_clock_01, Route.Years)
    LibrarySection.Favorites -> Look(R.drawable.ic_favourite, Route.Favorites)
    LibrarySection.Folders -> Look(R.drawable.ic_folder_01, Route.Folder())
    LibrarySection.Radio -> Look(R.drawable.ic_radio_01, Route.Radio)
    LibrarySection.Podcasts -> Look(R.drawable.ic_mic_01, Route.Podcasts)
}

@Composable
fun LibraryScreen(graph: Graph) {
    val nav = LocalActions.current.nav
    val found by graph.library.sections.collectAsState()
    Column(Modifier.fillMaxSize()) {
        AppBar()
        Title("Library", Modifier.padding(top = 8.dp))
        LazyColumn(Modifier.fillMaxSize()) {
            items(LibrarySection.offered(found)) { section ->
                ItemRow(
                    section.name, null, onClick = { nav.open(section.look.route) },
                    cover = { Glyph(section.look.icon, Modifier.padding(horizontal = 6.dp), size = 24.dp, tint = palette.muted) },
                )
            }
        }
    }
}

@Composable
private fun Title(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier.padding(start = 20.dp, end = 20.dp, bottom = 10.dp), style = Type.title, maxLines = 2, overflow = TextOverflow.Ellipsis)

private val SORTS = listOf(AlbumList.Name to "A–Z", AlbumList.Added to "Newest", AlbumList.MostPlayed to "Most played")

@Composable
fun AlbumsScreen(graph: Graph, source: AlbumSource) {
    val nav = LocalActions.current.nav
    var list by rememberSaveable { mutableStateOf((source as? AlbumSource.Sorted)?.list) }
    val chosen = list?.let(AlbumSource::Sorted) ?: source
    val feed = remember(chosen) { graph.library.feed(chosen) }
    val albums by feed.albums.collectAsState()
    val scope = rememberCoroutineScope()
    Column(Modifier.fillMaxSize()) {
        TopBar(nav::back)
        when (source) {
            is AlbumSource.Sorted -> {
                Title("Albums")
                Segments(SORTS.map { it.second }, SORTS.indexOfFirst { it.first == list }, Modifier.padding(horizontal = 20.dp)) { list = SORTS[it].first }
            }
            is AlbumSource.Genre -> Title(source.name)
            is AlbumSource.Decade -> Title("${source.first}s")
        }
        val all = albums.data
        LaunchedEffect(feed) { feed.open() }
        when {
            all.isNullOrEmpty() -> if (albums.loading) Busy() else if (albums.error != null) Failed(albums.error) { scope.launch { feed.open() } } else Notice("No albums here.")
            else -> key(chosen) {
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

/** A page with a title that waits for something to show. */
@Composable
fun <T : Any> LibraryPage(title: String, empty: String, load: () -> Flow<Loaded<T>>, isEmpty: (T) -> Boolean, content: @Composable (T) -> Unit) {
    var attempt by remember { mutableIntStateOf(0) }
    val found by remember(attempt) { load() }.collectAsState(Loaded())
    Column(Modifier.fillMaxSize()) {
        TopBar(LocalActions.current.nav::back)
        Title(title)
        val data = found.data
        when {
            data != null && !isEmpty(data) -> content(data)
            found.error != null -> Failed(found.error) { attempt++ }
            data == null || found.loading -> Busy()
            else -> Notice(empty)
        }
    }
}

@Composable
fun ArtistsScreen(graph: Graph) = LibraryPage("Artists", "No artists yet.", graph.library::artists, { it.isEmpty() }) { artists ->
    val state = rememberLazyListState()
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state, contentPadding = PaddingValues(bottom = 12.dp)) { items(artists, { it.id }) { ArtistRow(it) } }
        FastScroll(state, header = false)
    }
}

@Composable
fun GenresScreen(graph: Graph) = LibraryPage("Genres", "No genres yet.", graph.library::genres, { it.isEmpty() }) { genres ->
    val nav = LocalActions.current.nav
    ColorTiles(genres, { it.value }, { it.albumCount }) { nav.open(Route.Albums(AlbumSource.Genre(it.value))) }
}

@Composable
fun YearsScreen(graph: Graph) {
    val nav = LocalActions.current.nav
    val library by graph.library.searchable.collectAsState()
    var attempt by remember { mutableIntStateOf(0) }
    var read by remember { mutableStateOf(false) }
    LaunchedEffect(attempt) {
        read = false
        graph.library.openCatalog()
        read = true
    }
    val decades = remember(library) { library?.albums?.decades() }
    Column(Modifier.fillMaxSize()) {
        TopBar(nav::back)
        Title("Years")
        when {
            !decades.isNullOrEmpty() -> ColorTiles(decades, { "${it.first}s" }, { it.albums }) { nav.open(Route.Albums(AlbumSource.Decade(it.first))) }
            !read -> Busy()
            decades == null -> Failed(IOException()) { attempt++ }
            else -> Notice("No album has a release year.")
        }
    }
}

/** The colors of the desktop, chosen by the name in the same way. */
private val TILE_COLORS = listOf(
    0xFF7B8CFF to 0xFF4B4FD8, 0xFF2F6F86 to 0xFF163847, 0xFFF2895C to 0xFFC2452F, 0xFF5F6B7A to 0xFF2B323D,
    0xFFB07AD8 to 0xFF6A45B8, 0xFF3AA0E0 to 0xFF1F63B8, 0xFF2FB381 to 0xFF13775A, 0xFF8F3FF0 to 0xFF4A14B0,
    0xFFF0567A to 0xFFB0244F, 0xFFE8A020 to 0xFFB86A10, 0xFF45454C to 0xFF202024, 0xFF5A9E1A to 0xFF2F6610,
).map { (start, end) -> Brush.linearGradient(listOf(Color(start), Color(end))) }

private fun colorsOf(name: String) =
    TILE_COLORS[name.encodeToByteArray().fold(0uL) { hash, byte -> hash * 31u + byte.toUByte() }.mod(TILE_COLORS.size.toUInt()).toInt()]

@Composable
private fun <T> ColorTiles(all: List<T>, name: (T) -> String, albums: (T) -> Int, open: (T) -> Unit) = LazyVerticalGrid(
    GridCells.Adaptive(150.dp), Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 4.dp, bottom = 16.dp),
    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
) {
    items(all) { one ->
        Column(
            Modifier.fillMaxWidth().aspectRatio(1.7f).clip(RoundedCornerShape(14.dp)).background(colorsOf(name(one)))
                .clickable(role = Role.Button) { open(one) }.padding(14.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(name(one), style = Type.button.copy(fontSize = Type.heading.fontSize * 0.85f, lineHeight = Type.heading.lineHeight * 0.85f), color = Color.White, maxLines = 2, overflow = TextOverflow.Ellipsis)
            if (albums(one) > 0) Text(count(albums(one), "album"), style = Type.small, color = Color.White.copy(alpha = 0.8f))
        }
    }
}

@Composable
fun FolderScreen(graph: Graph, id: String?, name: String) {
    val actions = LocalActions.current
    LibraryPage(name, "This folder is empty.", { graph.library.folder(id) }, { it.isEmpty }) { inside ->
        val songs = inside.songs
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 12.dp)) {
            if (songs.isNotEmpty()) item("play") {
                Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    BigButton("Play", Modifier.weight(1f), R.drawable.ic_play) { actions.play(songs, 0, name) }
                    BigButton("Shuffle", Modifier.weight(1f), R.drawable.ic_shuffle, filled = false) { actions.shuffle(songs, name) }
                }
            }
            items(inside.folders, { "folder/${it.id}" }) { folder ->
                ItemRow(
                    folder.name, null, onClick = { actions.nav.open(Route.Folder(folder.id, folder.name)) },
                    cover = { Glyph(R.drawable.ic_folder_01, Modifier.padding(horizontal = 6.dp), size = 24.dp, tint = palette.muted) },
                )
            }
            itemsIndexed(songs, { i, song -> "${song.id}/$i" }) { i, song -> SongRow(graph, song) { actions.play(songs, i, name) } }
        }
    }
}
