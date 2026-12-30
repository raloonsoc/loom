package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.Artist
import loom.core.Found
import loom.core.SearchResult
import loom.core.SubsonicClient.StarKind
import loom.data.Loaded

@Composable
fun Segments(
    options: List<String>, selected: Int, modifier: Modifier = Modifier,
    corner: Dp = 12.dp, back: Color = palette.veil, chosen: Color = palette.veilStrong, rest: Color = palette.muted, onSelect: (Int) -> Unit,
) = Row(modifier.fillMaxWidth().background(back, RoundedCornerShape(corner)).padding(4.dp)) {
    options.forEachIndexed { i, label ->
        val on = i == selected
        Box(
            Modifier.weight(1f).height(40.dp).clip(RoundedCornerShape(corner - 3.dp)).background(if (on) chosen else Color.Transparent)
                .clickable(role = Role.Tab) { onSelect(i) }.semantics { this.selected = on },
            contentAlignment = Alignment.Center,
        ) { Line(label, Type.item.copy(fontSize = Type.button.fontSize), if (on) palette.text else rest) }
    }
}

@Composable
fun AlbumGrid(albums: List<Album>, short: List<Album> = emptyList(), state: LazyGridState = rememberLazyGridState(), head: (@Composable () -> Unit)? = null) = LazyVerticalGrid(
    GridCells.Adaptive(150.dp), Modifier.fillMaxSize(), state, contentPadding = PaddingValues(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 16.dp),
    horizontalArrangement = Arrangement.spacedBy(16.dp), verticalArrangement = Arrangement.spacedBy(18.dp),
) {
    if (head != null) item("head", { GridItemSpan(maxLineSpan) }) { Column { head() } }
    if (head != null && albums.isNotEmpty()) item("albums", { GridItemSpan(maxLineSpan) }) { FullWidth { Section("Albums") } }
    items(albums, { it.id }) { AlbumTile(it, withYear = head != null) }
    if (short.isNotEmpty()) item("short", { GridItemSpan(maxLineSpan) }) { FullWidth { Section("Singles & EPs") } }
    items(short, { it.id }) { AlbumTile(it, withYear = true) }
}

/** Undoes the side padding of the grid, for rows that bring their own. */
@Composable
private fun FullWidth(content: @Composable () -> Unit) = Layout({ Column { content() } }) { parts, limits ->
    val side = 20.dp.roundToPx()
    val placed = parts.single().measure(limits.copy(minWidth = limits.maxWidth + side * 2, maxWidth = limits.maxWidth + side * 2))
    layout(limits.maxWidth, placed.height) { placed.place(-side, 0) }
}

@Composable
fun AlbumTile(album: Album, modifier: Modifier = Modifier, withYear: Boolean = false, note: String? = null) {
    val nav = LocalActions.current.nav
    Tile(
        album.name, note ?: album.year?.takeIf { withYear && it > 0 }?.toString() ?: album.artist.orEmpty(), modifier,
        { nav.open(Route.AlbumPage(album.id)) }, { nav.sheet = Sheet.OfAlbum(album) },
    ) { CoverBox(album.coverArt, it, TILE, R.drawable.ic_disc_3, large = true) }
}

val TILE = RoundedCornerShape(14.dp)

/** A square picture with two lines under it. */
@Composable
fun Tile(title: String, note: String, modifier: Modifier = Modifier, onClick: () -> Unit, onLongClick: (() -> Unit)? = null, cover: @Composable (Modifier) -> Unit) =
    Column(modifier.clip(RoundedCornerShape(14.dp, 14.dp, 2.dp, 2.dp)).combinedClickable(onLongClick = onLongClick, onClick = onClick)) {
        cover(Modifier.fillMaxWidth().aspectRatio(1f))
        Line(title, modifier = Modifier.padding(top = 8.dp))
        Line(note, Type.small, palette.muted)
    }

@Composable
fun ArtistRow(artist: Artist, subtitle: String? = artist.albumCount.takeIf { it > 0 }?.let { count(it, "album") }) {
    val nav = LocalActions.current.nav
    ItemRow(artist.name, subtitle, onClick = { nav.open(Route.ArtistPage(artist.id)) }, cover = { Cover(artist.coverArt, 44.dp, shape = CircleShape, icon = R.drawable.ic_user_02) })
}

@Composable
fun AlbumRow(album: Album, note: String? = null) {
    val nav = LocalActions.current.nav
    ItemRow(
        album.name, album.artist, onClick = { nav.open(Route.AlbumPage(album.id)) }, onLongClick = { nav.sheet = Sheet.OfAlbum(album) },
        cover = { Cover(album.coverArt, 44.dp, icon = R.drawable.ic_disc_3) },
    ) {
        if (note != null) Text(note, style = Type.label, color = palette.muted)
        IconAction(R.drawable.ic_more_horizontal, "More options", size = 20.dp, tint = palette.muted) { nav.sheet = Sheet.OfAlbum(album) }
    }
}

fun androidx.compose.foundation.lazy.LazyListScope.results(graph: Graph, found: SearchResult, songsFirst: Boolean = false, onSong: (Int) -> Unit) {
    val songs = {
        if (found.song.isNotEmpty()) item { Section("Songs") }
        itemsIndexed(found.song, { i, s -> "s/${s.id}/$i" }) { i, song -> SongRow(graph, song) { onSong(i) } }
    }
    if (songsFirst) songs()
    if (found.artist.isNotEmpty()) item { Section("Artists") }
    items(found.artist, { "ar/${it.id}" }) { ArtistRow(it, "Artist") }
    if (found.album.isNotEmpty()) item { Section("Albums") }
    items(found.album, { "al/${it.id}" }) { AlbumRow(it) }
    if (!songsFirst) songs()
}

@Composable
fun SearchField(query: String, onChange: (String) -> Unit, hint: String, focus: Int = 0, onClose: (() -> Unit)? = null) {
    val requester = remember { FocusRequester() }
    val manager = LocalFocusManager.current
    LaunchedEffect(focus) { if (onClose != null || focus > 0) requester.requestFocus() }
    val shape = RoundedCornerShape(12.dp)
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp).height(48.dp).background(palette.surface, shape).border(1.dp, palette.border, shape).padding(start = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_search_01, size = 18.dp, tint = palette.muted)
        BasicTextField(
            query, onChange, Modifier.weight(1f).padding(horizontal = 10.dp).focusRequester(requester).semantics { contentDescription = hint },
            singleLine = true, textStyle = Type.body.copy(color = palette.text), cursorBrush = SolidColor(palette.accent),
            keyboardOptions = KeyboardOptions(KeyboardCapitalization.None, imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { manager.clearFocus() }),
            decorationBox = { field ->
                if (query.isEmpty()) Line(hint, Type.body, palette.muted)
                field()
            },
        )
        if (query.isNotEmpty() || onClose != null) IconAction(R.drawable.ic_add_01, if (query.isEmpty()) "Close search" else "Clear", Modifier.rotated45(), size = 18.dp, tint = palette.muted) {
            if (query.isEmpty()) onClose?.invoke() else onChange("")
        }
    }
}

@Composable
fun SearchScreen(graph: Graph) {
    val actions = LocalActions.current
    var query by rememberSaveable { mutableStateOf("") }
    val index by graph.library.searchable.collectAsState()
    var local by remember { mutableStateOf<Found?>(null) }
    // What the server found, and for which words.
    var remote by remember { mutableStateOf<Pair<String, SearchResult>?>(null) }
    var error by remember { mutableStateOf<IOException?>(null) }
    var busy by remember { mutableStateOf(false) }
    var attempt by remember { mutableIntStateOf(0) }
    val focus = LocalFocusManager.current
    val text = query.trim()
    LaunchedEffect(attempt) { graph.library.openCatalog() }
    LaunchedEffect(text, index) {
        local = if (text.isEmpty()) null else withContext(Dispatchers.Default) { index?.find(text) }
    }
    LaunchedEffect(text, attempt) {
        error = null
        busy = text.length >= 2
        if (!busy) return@LaunchedEffect
        delay(350)
        try {
            remote = text to graph.library.search(text)
        } catch (problem: IOException) {
            error = problem
        }
        busy = false
    }
    val found = remember(local, remote, text, index) {
        val more = remote?.takeIf { it.first == text }?.second
        val here = local ?: Found()
        if (text.isEmpty()) Found() else if (more == null) here else index?.add(here, more) ?: here.plus(more)
    }
    Column(Modifier.fillMaxSize().imePadding()) {
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, top = 12.dp, bottom = 6.dp, end = 24.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("Search", Modifier.weight(1f), style = Type.title)
            if (busy) Spinner()
        }
        SearchField(query, { query = it }, "Songs, artists, albums", actions.nav.searchFocus)
        val result = found.result
        val list = rememberLazyListState()
        // Better results may arrive above the ones on screen.
        LaunchedEffect(text) { list.requestScrollToItem(0) }
        LaunchedEffect(local) { if (!list.isScrollInProgress) list.requestScrollToItem(0) }
        LaunchedEffect(list.isScrollInProgress) { if (list.isScrollInProgress) focus.clearFocus() }
        LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(bottom = 12.dp)) {
            when {
                text.isEmpty() -> Unit
                result.isEmpty -> if (error != null) item { Failed(error) { attempt++ } } else if (!busy) item { Notice("Nothing found for “$text”.") }
                else -> results(graph, result, found.songsFirst) { i ->
                    focus.clearFocus()
                    actions.play(result.song, i, "Search")
                }
            }
        }
    }
}

@Composable
fun AlbumScreen(graph: Graph, id: String) {
    val actions = LocalActions.current
    val nav = actions.nav
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.album(id) }.collectAsState(Loaded())
    val stars by graph.library.starredIds.collectAsState()
    Column(Modifier.fillMaxSize()) {
        val album = loaded.data
        TopBar(nav::back) {
            if (album != null) {
                // The heart may be in another of its parts.
                val marked = album.ids.find { it in stars } ?: id
                Heart(marked in stars) { actions.star(marked, StarKind.Album) }
                IconAction(R.drawable.ic_more_horizontal, "Album options") { nav.sheet = Sheet.OfAlbum(album) }
            }
        }
        if (album == null) return@Column if (loaded.error != null) Failed(loaded.error) { attempt++ } else Busy()
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 12.dp)) {
            item("head") {
                val facts = listOfNotNull(album.artist, album.year?.takeIf { it > 0 }?.toString(), count(album.song.size, "song"), clockLong(album.song.sumOf { it.duration }))
                Head(
                    album.coverArt, album.name, facts.joinToString(" · "), R.drawable.ic_disc_3, album.song.isNotEmpty(),
                    { actions.play(album.song, 0, album.name) }, { actions.shuffle(album.song, album.name) },
                ) { }
            }
            val discs = album.song.map { it.disc }.distinct().size > 1
            itemsIndexed(album.song, { i, s -> "${s.id}/$i" }) { i, song ->
                if (discs && (i == 0 || album.song[i - 1].disc != song.disc)) Section("Disc ${song.disc}")
                SongRow(graph, song, number = song.number, showCover = false) { actions.play(album.song, i, album.name) }
            }
        }
    }
}

@Composable
fun Heart(on: Boolean, size: androidx.compose.ui.unit.Dp = 22.dp, onClick: () -> Unit) = IconAction(
    if (on) R.drawable.ic_favourite_filled else R.drawable.ic_favourite, if (on) "Remove from favorites" else "Add to favorites",
    size = size, tint = if (on) palette.heart else palette.text, onClick = onClick,
)

@Composable
fun ArtistScreen(graph: Graph, id: String) {
    val actions = LocalActions.current
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.artist(id) }.collectAsState(Loaded())
    val stars by graph.library.starredIds.collectAsState()
    Column(Modifier.fillMaxSize()) {
        val artist = loaded.data
        TopBar(actions.nav::back) { if (artist != null) Heart(id in stars) { actions.star(id, StarKind.Artist) } }
        if (artist == null) return@Column if (loaded.error != null) Failed(loaded.error) { attempt++ } else Busy()
        val top by remember(artist.name) { graph.library.topSongs(artist) }.collectAsState(Loaded())
        val (short, long) = remember(artist) { artist.album.partition { it.short } }
        AlbumGrid(long, short) {
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
                Cover(artist.coverArt, 140.dp, shape = CircleShape, icon = R.drawable.ic_user_02, large = true)
                Text(artist.name, Modifier.padding(top = 14.dp), style = Type.heading)
                Text(count(artist.album.size, "release"), style = Type.small, color = palette.muted)
            }
            val songs = top.data.orEmpty()
            if (songs.isNotEmpty()) FullWidth {
                Section("Top songs")
                songs.forEachIndexed { i, song -> SongRow(graph, song, subtitle = song.album) { actions.play(songs, i, artist.name) } }
            }
        }
    }
}
