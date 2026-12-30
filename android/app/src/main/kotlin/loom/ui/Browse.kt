package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.Artist
import loom.core.Ground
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
fun AlbumGrid(graph: Graph, albums: List<Album>, short: List<Album> = emptyList(), state: LazyGridState = rememberLazyGridState(), ofArtist: Boolean = false, head: @Composable () -> Unit) {
    val queue = graph.playback.queue.collectAsState()
    val now by remember { derivedStateOf { queue.value.current?.song?.albumPage } }
    val tile: @Composable (Album) -> Unit = { album ->
        AlbumTile(album, withYear = ofArtist, mark = if (now != null && now in album.ids) ({ PlayingMark(graph) }) else null)
    }
    LazyVerticalGrid(
        GridCells.Adaptive(150.dp), Modifier.fillMaxSize(), state, contentPadding = pagePadding(20.dp, if (ofArtist) 8.dp else 0.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item("head", { GridItemSpan(maxLineSpan) }) { Column { head() } }
        if (ofArtist && albums.isNotEmpty()) item("albums", { GridItemSpan(maxLineSpan) }) { FullWidth { Section("Albums") } }
        items(albums, { it.id }) { tile(it) }
        if (short.isNotEmpty()) item("short", { GridItemSpan(maxLineSpan) }) { FullWidth { Section("Singles & EPs") } }
        items(short, { it.id }) { tile(it) }
    }
}

/** Over the cover of the album that plays, so dark in both themes. */
@Composable
private fun PlayingMark(graph: Graph) {
    val playing by graph.playback.playing.collectAsState()
    Box(Modifier.padding(9.dp).size(36.dp).background(Color(Ground.Dark.surface).copy(alpha = 0.86f), CircleShape), contentAlignment = Alignment.Center) {
        PlayingBars(playing, color = ON_COVER)
    }
}

/** Undoes the side padding of the grid, for rows that bring their own. */
@Composable
private fun FullWidth(content: @Composable () -> Unit) = Layout({ Column { content() } }) { parts, limits ->
    val side = 20.dp.roundToPx()
    val placed = parts.single().measure(limits.copy(minWidth = limits.maxWidth + side * 2, maxWidth = limits.maxWidth + side * 2))
    layout(limits.maxWidth, placed.height) { placed.place(-side, 0) }
}

@Composable
fun AlbumTile(album: Album, modifier: Modifier = Modifier, withYear: Boolean = false, note: String? = null, mark: (@Composable () -> Unit)? = null) {
    val nav = LocalActions.current.nav
    Tile(
        album.name, note ?: album.year?.takeIf { withYear && it > 0 }?.toString() ?: album.artist.orEmpty(), modifier,
        { nav.open(Route.AlbumPage(album.id)) }, { nav.sheet = Sheet.OfAlbum(album) },
    ) {
        Box(it, Alignment.BottomEnd) {
            CoverBox(album.coverArt, Modifier.fillMaxSize(), TILE, R.drawable.ic_disc_3, large = true)
            mark?.invoke()
        }
    }
}

val TILE = RoundedCornerShape(18.dp)

/** A square picture with two lines under it. */
@Composable
fun Tile(title: String, note: String?, modifier: Modifier = Modifier, onClick: () -> Unit, onLongClick: (() -> Unit)? = null, cover: @Composable (Modifier) -> Unit) =
    Column(modifier.clip(RoundedCornerShape(18.dp, 18.dp, 4.dp, 4.dp)).combinedClickable(onLongClick = onLongClick, onClick = onClick)) {
        cover(Modifier.fillMaxWidth().aspectRatio(1f))
        Line(title, Type.item.copy(fontWeight = FontWeight.SemiBold), modifier = Modifier.padding(top = 9.dp))
        if (note != null) Line(note, Type.small, palette.muted)
    }

@Composable
fun ArtistRow(artist: Artist, subtitle: String? = artist.albumCount.takeIf { it > 0 }?.let { count(it, "album") }) {
    val nav = LocalActions.current.nav
    ItemRow(artist.name, subtitle, onClick = { nav.open(Route.ArtistPage(artist.id)) }, cover = { Cover(artist.coverArt, 44.dp, shape = CircleShape, icon = R.drawable.ic_user_02) })
}

@Composable
fun AlbumRow(album: Album) {
    val nav = LocalActions.current.nav
    ItemRow(
        album.name, album.artist, onClick = { nav.open(Route.AlbumPage(album.id)) }, onLongClick = { nav.sheet = Sheet.OfAlbum(album) },
        cover = { Cover(album.coverArt, 44.dp, icon = R.drawable.ic_disc_3) },
    ) {
        IconAction(R.drawable.ic_more_horizontal, "More options", size = 20.dp, tint = palette.muted) { nav.sheet = Sheet.OfAlbum(album) }
    }
}

/** The artists and albums among the favorites. */
fun LazyListScope.others(found: SearchResult) {
    if (found.artist.isNotEmpty()) item { Section("Artists") }
    items(found.artist, { "ar/${it.id}" }) { ArtistRow(it, "Artist") }
    if (found.album.isNotEmpty()) item { Section("Albums") }
    items(found.album, { "al/${it.id}" }) { AlbumRow(it) }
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
        AlbumGrid(graph, long, short, ofArtist = true) {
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
