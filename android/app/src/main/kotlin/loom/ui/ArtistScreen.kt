package loom.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.emptyFlow
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.Artist
import loom.core.ArtistInfo
import loom.core.Song
import loom.core.SubsonicClient.StarKind
import loom.core.newestFirst
import loom.core.picture
import loom.core.releases
import loom.data.Loaded

private const val SINGLES = "Singles & EPs"
private const val FEW_SONGS = 5
private const val FEW_ALBUMS = 4

@Composable
fun ArtistScreen(graph: Graph, id: String) {
    val actions = LocalActions.current
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.artist(id) }.collectAsState(Loaded())
    val stars by graph.library.starredIds.collectAsState()
    val artist = loaded.data
    PicturePage(
        artist?.name, artist?.picture,
        missing = { if (loaded.error != null) Failed(loaded.error) { attempt++ } else Busy() },
        buttons = { panel ->
            val on = id in stars
            RoundAction(
                if (on) R.drawable.ic_favourite_filled else R.drawable.ic_favourite, if (on) "Remove from favorites" else "Add to favorites",
                tint = if (on) HEART_ON_COVER else ON_COVER, back = panel.color,
            ) { actions.star(id, StarKind.Artist) }
        },
    ) { list, high, page -> if (artist != null) ArtistPage(graph, artist, list, high, page) }
}

@Composable
private fun ArtistPage(graph: Graph, artist: Artist, list: LazyListState, high: Dp, page: State<Color>) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val actions = LocalActions.current
    val nav = actions.nav
    // Without them, the page is still complete.
    val top by remember(artist.id, artist.name) { graph.library.topSongs(artist) }.collectAsState(Loaded())
    val info by remember(artist.id) { graph.library.artistInfo(artist.id) }.collectAsState(Loaded())
    val songs = top.data.orEmpty()
    val about = info.data ?: ArtistInfo()
    val (short, long) = remember(artist) { artist.newestFirst.partition { it.short } }
    val columns = ((maxWidth - SIDE * 2 + BETWEEN) / (TILE_WIDTH + BETWEEN)).toInt().coerceAtLeast(1)
    LazyColumn(Modifier.fillMaxSize(), list, contentPadding = pagePadding()) {
        item("head") {
            PictureHead(artist.name, AnnotatedString(artist.releases), artist.picture, R.drawable.ic_user_02, high, page)
            PlayRow(true, { if (songs.isEmpty()) actions.playArtist(artist) else actions.play(songs, 0, artist.name) }, { actions.startMix(artist) }, other = "Start mix")
        }
        if (songs.isNotEmpty()) topSongs(graph, artist, songs, actions)
        if (long.isNotEmpty()) albums(long, columns)
        if (short.isNotEmpty()) item("short") {
            Heading(SINGLES, if (short.size > FEW_ALBUMS) ({ nav.open(Route.Singles(artist.id)) }) else null)
            Tiles(short, { it.id }) { AlbumTile(it, Modifier.width(132.dp), note = it.yearText.orEmpty()) }
        }
        if (about.similar.isNotEmpty()) item("similar") {
            Heading("Similar artists")
            Tiles(about.similar, { it.id }) { ArtistTile(it) }
        }
        about.text?.let { item("about") { About(it) } }
    }
}

private fun LazyListScope.topSongs(graph: Graph, artist: Artist, songs: List<Song>, actions: Actions) {
    item("top") { Heading("Top songs", if (songs.size > FEW_SONGS) ({ actions.nav.open(Route.TopSongs(artist.id)) }) else null) }
    itemsIndexed(songs.take(FEW_SONGS), { i, song -> "${song.id}/$i" }) { i, song ->
        SongRow(graph, song, subtitle = song.album) { actions.play(songs, i, artist.name) }
    }
}

private val SIDE = 20.dp
private val BETWEEN = 14.dp

private fun LazyListScope.albums(all: List<Album>, columns: Int) {
    item("albums") { Heading("Albums") }
    items(all.chunked(columns), { "row/${it.first().id}" }) { row ->
        Row(Modifier.fillMaxWidth().padding(start = SIDE, end = SIDE, bottom = 18.dp), Arrangement.spacedBy(BETWEEN)) {
            row.forEach { AlbumTile(it, Modifier.weight(1f), note = it.yearAndSongs) }
            repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
        }
    }
}

/** A few lines of the text, and the rest once it is touched. */
@Composable
private fun About(text: String) = Column {
    var open by rememberSaveable { mutableStateOf(false) }
    var cut by remember { mutableStateOf(false) }
    Heading("About")
    Column(
        Modifier.padding(horizontal = 10.dp).clip(RoundedCornerShape(14.dp)).clickable(open || cut, role = Role.Button) { open = !open }
            .fillMaxWidth().padding(horizontal = 10.dp, vertical = 4.dp),
    ) {
        Text(text, style = Type.body, color = palette.muted, maxLines = if (open) Int.MAX_VALUE else 3, overflow = TextOverflow.Ellipsis, onTextLayout = { if (!open) cut = it.hasVisualOverflow })
        if (open || cut) Text(if (open) "Read less" else "Read more", Modifier.padding(vertical = 6.dp), style = Type.button)
    }
}

@Composable
fun ArtistTile(artist: Artist) {
    val nav = LocalActions.current.nav
    Column(Modifier.width(96.dp).clip(RoundedCornerShape(18.dp)).clickable(role = Role.Button) { nav.open(Route.ArtistPage(artist.id)) }, horizontalAlignment = Alignment.CenterHorizontally) {
        Cover(artist.coverArt, 96.dp, shape = CircleShape, icon = R.drawable.ic_user_02, large = true)
        Text(artist.name, Modifier.padding(top = 8.dp, bottom = 4.dp), style = Type.small.copy(fontWeight = FontWeight.SemiBold), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
fun TopSongsScreen(graph: Graph, id: String) {
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.artist(id) }.collectAsState(Loaded())
    val artist = loaded.data
    val top by remember(artist?.name, attempt) { if (artist != null) graph.library.topSongs(artist) else emptyFlow() }.collectAsState(Loaded())
    val songs = top.data.takeIf { artist != null }
    LitPage(graph, rememberCoverColors(artist?.picture)) {
        val name = artist?.name.orEmpty()
        SongsPage(
            graph, name, songs, "This artist has no songs.", "Search in these songs",
            waiting = { (loaded.error ?: top.error)?.let { error -> Failed(error) { attempt++ } } ?: Busy() },
        ) {
            SongsHead(name, listOfNotNull("Top songs", songs?.let { count(it.size, "song") }), songs.orEmpty()) { modifier, shape ->
                CoverBox(artist?.picture, modifier, shape, R.drawable.ic_user_02, large = true, iconSize = 56.dp)
            }
        }
    }
}

@Composable
fun SinglesScreen(graph: Graph, id: String) = Column(Modifier.fillMaxSize()) {
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.artist(id) }.collectAsState(Loaded())
    TopBar(LocalActions.current.nav::back)
    val all = remember(loaded.data) { loaded.data?.newestFirst?.filter { it.short } }
    if (all == null) return@Column if (loaded.error != null) Failed(loaded.error) { attempt++ } else Busy()
    AlbumGrid(graph, all, ofArtist = true) { Text(SINGLES, Modifier.padding(bottom = 10.dp), style = Type.title) }
}
