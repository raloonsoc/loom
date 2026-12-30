package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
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
import loom.core.Song
import loom.core.Top
import loom.core.top

@Composable
fun SearchField(query: String, onChange: (String) -> Unit, hint: String, focus: Int = 0, onClose: (() -> Unit)? = null) {
    val requester = remember { FocusRequester() }
    val manager = LocalFocusManager.current
    LaunchedEffect(focus) { if (onClose != null || focus > 0) requester.requestFocus() }
    val shape = CircleShape
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp).heightIn(min = 52.dp).background(palette.raised, shape).border(1.dp, palette.edge, shape).padding(start = 18.dp, end = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_search_01, size = 20.dp, tint = palette.text)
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

/** What a search shows. */
private enum class Filter { All, Songs, Albums, Artists }

/** How many songs are shown with everything else. */
private const val FIRST_SONGS = 4

@Composable
fun SearchScreen(graph: Graph) {
    val actions = LocalActions.current
    var query by rememberSaveable { mutableStateOf("") }
    var filter by rememberSaveable { mutableStateOf(Filter.All) }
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
    val result = remember(local, remote, text, index) {
        val more = remote?.takeIf { it.first == text }?.second
        val here = local ?: Found()
        (if (text.isEmpty()) Found() else if (more == null) here else index?.add(here, more) ?: here.plus(more)).result
    }
    val play = { at: Int ->
        focus.clearFocus()
        actions.play(result.song, at, "Search")
    }
    UnderTitle(
        Unit, Modifier.imePadding(),
        title = { TabTitle("Search") { if (busy) Spinner(Modifier.padding(end = 6.dp)) } },
        tabs = {
            SearchField(query, { query = it }, "Songs, artists, albums", actions.nav.searchFocus)
            if (text.isNotEmpty()) Filters(filter) { filter = it }
        },
    ) {
        val list = rememberLazyListState()
        // Better results may arrive above the ones on screen.
        LaunchedEffect(text, filter) { list.requestScrollToItem(0) }
        LaunchedEffect(local) { if (!list.isScrollInProgress) list.requestScrollToItem(0) }
        LaunchedEffect(list.isScrollInProgress) { if (list.isScrollInProgress) focus.clearFocus() }
        LazyColumn(Modifier.fillMaxSize(), list, contentPadding = pagePadding()) {
            when {
                text.isEmpty() -> Unit
                result.isEmpty -> if (error != null) item { Failed(error) { attempt++ } } else if (!busy) item { Notice("Nothing found for “$text”.") }
                filter == Filter.All -> everything(graph, result, text, play) { filter = it }
                filter == Filter.Songs && result.song.isNotEmpty() -> itemsIndexed(result.song, { i, s -> "s/${s.id}/$i" }) { i, song -> SongRow(graph, song) { play(i) } }
                filter == Filter.Albums && result.album.isNotEmpty() -> items(result.album, { "al/${it.id}" }) { AlbumRow(it) }
                filter == Filter.Artists && result.artist.isNotEmpty() -> items(result.artist, { "ar/${it.id}" }) { ArtistRow(it, "Artist") }
                !busy -> item { Notice("No ${filter.name.lowercase()} found for “$text”.") }
            }
        }
    }
}

private fun LazyListScope.everything(graph: Graph, found: SearchResult, text: String, play: (Int) -> Unit, only: (Filter) -> Unit) {
    val top = found.top(text)
    if (top != null) item("top") {
        Heading("Top result")
        TopResult(top) { play(found.song.indexOf(it)) }
    }
    // What is the top result is not repeated under it.
    val songs = found.song.withIndex().filter { top != Top.OfSong(it.value) }
    val artists = found.artist.filter { top != Top.OfArtist(it) }
    val albums = found.album.filter { top != Top.OfAlbum(it) }
    if (songs.isNotEmpty()) {
        item("songs") { Heading("Songs", if (songs.size > FIRST_SONGS) ({ only(Filter.Songs) }) else null) }
        items(songs.take(FIRST_SONGS), { "s/${it.value.id}/${it.index}" }) { (at, song) -> SongRow(graph, song) { play(at) } }
    }
    if (artists.isNotEmpty()) item("artists") {
        Heading("Artists")
        Tiles(artists, { it.id }) { ArtistTile(it) }
    }
    if (albums.isNotEmpty()) item("albums") {
        Heading("Albums")
        Tiles(albums, { it.id }) { AlbumTile(it, Modifier.width(TILE_WIDTH)) }
    }
}

@Composable
private fun Filters(chosen: Filter, onChoose: (Filter) -> Unit) = Row(
    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 4.dp), Arrangement.spacedBy(8.dp),
) {
    Filter.entries.forEach { filter ->
        val on = filter == chosen
        Box(
            Modifier.clip(CircleShape).background(if (on) palette.text else palette.veil).clickable(role = Role.Tab) { onChoose(filter) }
                .semantics { selected = on }.heightIn(min = 44.dp).padding(horizontal = 18.dp),
            contentAlignment = Alignment.Center,
        ) { Line(filter.name, Type.button, if (on) palette.page else palette.text) }
    }
}

@Composable
private fun TopResult(top: Top, onPlay: (Song) -> Unit) {
    val actions = LocalActions.current
    val nav = actions.nav
    when (top) {
        is Top.OfArtist -> TopCard(top.artist.coverArt, top.artist.name, "Artist", R.drawable.ic_user_02, CircleShape, { nav.open(Route.ArtistPage(top.artist.id)) })
        is Top.OfAlbum -> {
            val album = top.album
            TopCard(
                album.coverArt, album.name, listOfNotNull("Album", album.artist).joinToString(" · "), R.drawable.ic_disc_3, TILE,
                { nav.open(Route.AlbumPage(album.id)) }, { nav.sheet = Sheet.OfAlbum(album) }, { actions.withAlbum(album.id) { actions.play(it, 0, album.name) } },
            )
        }
        is Top.OfSong -> {
            val song = top.song
            TopCard(song.coverArt, song.title, "Song · ${song.subtitle}", song.icon, TILE, { onPlay(song) }, { nav.sheet = Sheet.OfSong(song) }, { onPlay(song) })
        }
    }
}

@Composable
private fun TopCard(cover: String?, title: String, note: String, icon: Int, shape: Shape, onOpen: () -> Unit, onHold: (() -> Unit)? = null, onPlay: (() -> Unit)? = null) = Row(
    Modifier.fillMaxWidth().padding(horizontal = 20.dp).clip(RoundedCornerShape(28.dp)).background(palette.veil)
        .combinedClickable(onLongClick = onHold, onClick = onOpen).padding(12.dp),
    Arrangement.spacedBy(14.dp), Alignment.CenterVertically,
) {
    Cover(cover, 92.dp, shape = shape, icon = icon, large = true)
    Column(Modifier.weight(1f), Arrangement.spacedBy(3.dp)) {
        Text(title, style = Type.shelf, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Line(note, Type.small, palette.muted)
    }
    if (onPlay != null) RoundAction(R.drawable.ic_play, "Play $title", side = 48.dp, tint = palette.page, back = palette.text, edge = Color.Transparent, onClick = onPlay)
}

@Composable
private fun ArtistTile(artist: Artist) {
    val nav = LocalActions.current.nav
    Column(Modifier.width(96.dp).clip(RoundedCornerShape(18.dp)).clickable(role = Role.Button) { nav.open(Route.ArtistPage(artist.id)) }, horizontalAlignment = Alignment.CenterHorizontally) {
        Cover(artist.coverArt, 96.dp, shape = CircleShape, icon = R.drawable.ic_user_02, large = true)
        Text(artist.name, Modifier.padding(top = 8.dp, bottom = 4.dp), style = Type.small.copy(fontWeight = FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}
