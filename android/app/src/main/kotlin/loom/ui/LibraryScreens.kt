package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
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
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntSize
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
import loom.data.AlbumLayout
import loom.data.Loaded

private val LibrarySection.icon get() = when (this) {
    LibrarySection.Albums -> R.drawable.ic_disc_3
    LibrarySection.Artists -> R.drawable.ic_user_02
    LibrarySection.Genres -> R.drawable.ic_music_note_01
    LibrarySection.Years -> R.drawable.ic_clock_01
    LibrarySection.Favorites -> R.drawable.ic_favourite
    LibrarySection.Folders -> R.drawable.ic_folder_01
    LibrarySection.Radio -> R.drawable.ic_radio_01
    LibrarySection.Podcasts -> R.drawable.ic_mic_01
    LibrarySection.Downloads -> R.drawable.ic_download
}

@Composable
fun LibraryScreen(graph: Graph) {
    val nav = LocalActions.current.nav
    val found by graph.library.sections.collectAsState()
    val offered = LibrarySection.offered(found)
    // The server may have stopped offering the one that was open.
    val section = nav.section.takeIf { it in offered } ?: LibrarySection.Albums
    val holder = rememberSaveableStateHolder()
    UnderTitle(section, title = { TabTitle("Library") { if (section == LibrarySection.Albums) LayoutPicker(graph) } }, tabs = { Sections(offered, section) { nav.section = it } }) {
        holder.SaveableStateProvider(section) {
            when (section) {
                LibrarySection.Albums -> Albums(graph, AlbumSource.Sorted(AlbumList.Name), whole = true)
                LibrarySection.Artists -> Artists(graph)
                LibrarySection.Genres -> Genres(graph)
                LibrarySection.Years -> Years(graph)
                LibrarySection.Favorites -> Favorites(graph) { songs, play, shuffle -> if (songs.isNotEmpty()) PlayRow(true, play, shuffle) }
                LibrarySection.Folders -> Folder(graph, null, "Folders")
                LibrarySection.Radio -> Radio(graph)
                LibrarySection.Podcasts -> Podcasts(graph)
                LibrarySection.Downloads -> LazyColumn(Modifier.fillMaxSize(), contentPadding = pagePadding()) { item { DownloadedLists(graph) } }
            }
        }
    }
}

@Composable
private fun Sections(all: List<LibrarySection>, chosen: LibrarySection, onChoose: (LibrarySection) -> Unit) = Box(
    Modifier.fillMaxWidth().padding(vertical = 6.dp).horizontalScroll(rememberScrollState()).padding(horizontal = 20.dp),
) {
    Row(Modifier.background(palette.raised, CircleShape).border(1.dp, palette.edge, CircleShape).padding(4.dp)) {
        all.forEach { section ->
            val on = section == chosen
            val place = remember { BringIntoViewRequester() }
            var size by remember { mutableStateOf(IntSize.Zero) }
            val beside = with(LocalDensity.current) { 72.dp.toPx() }
            // With a part of the ones beside it, to show that there are more.
            LaunchedEffect(on, size) { if (on && size != IntSize.Zero) place.bringIntoView(Rect(-beside, 0f, size.width + beside, size.height.toFloat())) }
            Row(
                Modifier.bringIntoViewRequester(place).onSizeChanged { size = it }.clip(CircleShape).background(if (on) palette.veilStrong else Color.Transparent)
                    .clickable(role = Role.Tab) { onChoose(section) }.semantics { selected = on }.heightIn(min = 44.dp).padding(start = 13.dp, end = 16.dp),
                Arrangement.spacedBy(7.dp), Alignment.CenterVertically,
            ) {
                Glyph(section.icon, size = 19.dp)
                Line(section.name, Type.button)
            }
        }
    }
}

private val AlbumLayout.icon get() = if (this == AlbumLayout.Grid) R.drawable.ic_grid_view else R.drawable.ic_list_view

/** How the albums are shown, which is remembered. */
@Composable
private fun LayoutPicker(graph: Graph) {
    val chosen by graph.settings.albumLayout.flow.collectAsState()
    Row(Modifier.background(palette.raised, CircleShape).border(1.dp, palette.edge, CircleShape).padding(4.dp)) {
        AlbumLayout.entries.forEach { layout ->
            val on = layout == chosen
            Box(
                Modifier.size(48.dp, 40.dp).clip(CircleShape).background(if (on) palette.veilStrong else Color.Transparent)
                    .clickable(role = Role.Tab) { graph.settings.albumLayout.value = layout }.semantics { selected = on },
                contentAlignment = Alignment.Center,
            ) { Glyph(layout.icon, size = 20.dp, label = layout.name) }
        }
    }
}

@Composable
private fun Title(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier.padding(start = 20.dp, end = 20.dp, bottom = 10.dp), style = Type.title, maxLines = 2, overflow = TextOverflow.Ellipsis)

private val SORTS = listOf(AlbumList.Name to "A–Z", AlbumList.Artist to "Artist", AlbumList.Added to "Newest", AlbumList.MostPlayed to "Most played")

@Composable
fun AlbumsScreen(graph: Graph, source: AlbumSource) = Column(Modifier.fillMaxSize()) {
    TopBar(LocalActions.current.nav::back)
    Title(
        when (source) {
            is AlbumSource.Sorted -> "Albums"
            is AlbumSource.Genre -> source.name
            is AlbumSource.Decade -> "${source.first}s"
        },
    )
    Albums(graph, source)
}

/** The [whole] library, or something in it. */
@Composable
private fun Albums(graph: Graph, source: AlbumSource, whole: Boolean = false) {
    var list by rememberSaveable { mutableStateOf((source as? AlbumSource.Sorted)?.list) }
    val chosen = list?.let(AlbumSource::Sorted) ?: source
    val feed = remember(chosen) { graph.library.feed(chosen) }
    val albums by feed.albums.collectAsState()
    val read by feed.total.collectAsState()
    val catalog by graph.library.searchable.collectAsState()
    // The server never says how many there are. The most played are only those that have been played.
    val total = read ?: catalog?.albums?.size?.takeIf { list != null && list != AlbumList.MostPlayed }
    val layout by graph.settings.albumLayout.flow.collectAsState()
    val scope = rememberCoroutineScope()
    val all = albums.data
    LaunchedEffect(feed) { feed.open() }
    val head = @Composable { AlbumsHead(total, whole, list) { list = it } }
    if (all.isNullOrEmpty()) return Column(Modifier.padding(horizontal = 20.dp)) {
        head()
        if (albums.loading) Busy() else if (albums.error != null) Failed(albums.error) { scope.launch { feed.open() } } else Notice("No albums here.")
    }
    // Each list starts from its beginning.
    key(chosen, layout) {
        val nearEnd = when (layout) {
            AlbumLayout.Grid -> {
                val state = rememberLazyGridState()
                AlbumGrid(graph, all, state = state, head = head)
                remember { derivedStateOf { state.layoutInfo.run { (visibleItemsInfo.lastOrNull()?.index ?: 0) >= totalItemsCount - AHEAD } } }
            }
            AlbumLayout.List -> {
                val state = rememberLazyListState()
                AlbumList(graph, all, state, head)
                remember { derivedStateOf { state.layoutInfo.run { (visibleItemsInfo.lastOrNull()?.index ?: 0) >= totalItemsCount - AHEAD } } }
            }
        }.value
        LaunchedEffect(nearEnd, all) { if (nearEnd) feed.more() }
    }
}

/** How many albums there are, if it is known, and what can be done with all of them. */
@Composable
private fun AlbumsHead(total: Int?, whole: Boolean, list: AlbumList?, onSort: (AlbumList) -> Unit) =
    // Very large text needs more than one line.
    FlowRow(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, itemVerticalAlignment = Alignment.CenterVertically) {
        Text(total?.let { count(it, "album") }.orEmpty(), style = Type.body, color = palette.muted)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            if (whole) ShuffleLibrary()
            if (list != null) Sort(list, onSort)
        }
    }

@Composable
private fun ShuffleLibrary() {
    val actions = LocalActions.current
    val scope = rememberCoroutineScope()
    // The library may have to be read first.
    var starting by remember { mutableStateOf(false) }
    HeadButton(R.drawable.ic_shuffle, "Shuffle", "Shuffle library", Role.Button, !starting) {
        scope.launch {
            starting = true
            actions.shuffleLibrary().join()
            starting = false
        }
    }
}

@Composable
private fun Sort(list: AlbumList, onSort: (AlbumList) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        HeadButton(R.drawable.ic_arrow_up_down, SORTS.first { it.first == list }.second, "Sort albums", Role.DropdownList) { open = true }
        DropdownMenu(open, { open = false }, shape = RoundedCornerShape(18.dp), containerColor = palette.raised) {
            SORTS.forEach { (sort, label) ->
                DropdownMenuItem(
                    { Text(label, style = Type.item, color = palette.text) }, { open = false; onSort(sort) }, Modifier.semantics { selected = sort == list },
                    trailingIcon = if (sort == list) ({ Glyph(R.drawable.ic_tick_02, tint = palette.accent) }) else null,
                )
            }
        }
    }
}

@Composable
private fun HeadButton(icon: Int, text: String, label: String, role: Role, enabled: Boolean = true, onClick: () -> Unit) = Row(
    Modifier.clip(CircleShape).clickable(enabled, label, role, onClick = onClick).heightIn(min = 48.dp).padding(start = 12.dp).alpha(if (enabled) 1f else 0.4f),
    Arrangement.spacedBy(7.dp), Alignment.CenterVertically,
) {
    Glyph(icon, size = 18.dp)
    Line(text, Type.button)
}

/** How many albums before the end the next ones are asked for. */
private const val AHEAD = 30

/** A page with a title that waits for something to show. */
@Composable
fun <T : Any> LibraryPage(title: String, empty: String, load: () -> Flow<Loaded<T>>, isEmpty: (T) -> Boolean, content: @Composable (T) -> Unit) =
    Column(Modifier.fillMaxSize()) {
        TopBar(LocalActions.current.nav::back)
        Title(title)
        Waiting(empty, load, isEmpty, content)
    }

@Composable
fun <T : Any> Waiting(empty: String, load: () -> Flow<Loaded<T>>, isEmpty: (T) -> Boolean, content: @Composable (T) -> Unit) {
    var attempt by remember { mutableIntStateOf(0) }
    val found by remember(attempt) { load() }.collectAsState(Loaded())
    val data = found.data
    when {
        data != null && !isEmpty(data) -> content(data)
        found.error != null -> Failed(found.error) { attempt++ }
        data == null || found.loading -> Busy()
        else -> Notice(empty)
    }
}

@Composable
private fun Artists(graph: Graph) = Waiting("No artists yet.", graph.library::artists, { it.isEmpty() }) { artists ->
    val state = rememberLazyListState()
    Box(Modifier.fillMaxSize()) {
        LazyColumn(Modifier.fillMaxSize(), state, contentPadding = pagePadding()) { items(artists, { it.id }) { ArtistRow(it) } }
        FastScroll(state, header = false)
    }
}

@Composable
private fun Genres(graph: Graph) = Waiting("No genres yet.", graph.library::genres, { it.isEmpty() }) { genres ->
    val nav = LocalActions.current.nav
    ColorTiles(genres, { it.value }, { it.albumCount }) { nav.open(Route.Albums(AlbumSource.Genre(it.value))) }
}

@Composable
private fun Years(graph: Graph) {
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
    when {
        !decades.isNullOrEmpty() -> ColorTiles(decades, { "${it.first}s" }, { it.albums }) { nav.open(Route.Albums(AlbumSource.Decade(it.first))) }
        !read -> Busy()
        decades == null -> Failed(IOException()) { attempt++ }
        else -> Notice("No album has a release year.")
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
    GridCells.Adaptive(150.dp), Modifier.fillMaxSize(), contentPadding = pagePadding(20.dp, 4.dp),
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
fun FolderScreen(graph: Graph, id: String, name: String) = Column(Modifier.fillMaxSize()) {
    TopBar(LocalActions.current.nav::back)
    Title(name)
    Folder(graph, id, name)
}

/** Without an [id], the one that has all the others. */
@Composable
private fun Folder(graph: Graph, id: String?, name: String) = Waiting("This folder is empty.", { graph.library.folder(id) }, { it.isEmpty }) { inside ->
    val actions = LocalActions.current
    val songs = inside.songs
    LazyColumn(Modifier.fillMaxSize(), contentPadding = pagePadding()) {
        if (songs.isNotEmpty()) item("play") { PlayRow(true, { actions.play(songs, 0, name) }, { actions.shuffle(songs, name) }) }
        items(inside.folders, { "folder/${it.id}" }) { folder ->
            ItemRow(
                folder.name, null, onClick = { actions.nav.open(Route.Folder(folder.id, folder.name)) },
                cover = { Glyph(R.drawable.ic_folder_01, Modifier.padding(horizontal = 6.dp), size = 24.dp, tint = palette.muted) },
            )
        }
        itemsIndexed(songs, { i, song -> "${song.id}/$i" }) { i, song -> SongRow(graph, song) { actions.play(songs, i, name) } }
    }
}
