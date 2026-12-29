package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.AlbumList
import loom.core.AlbumSource
import loom.core.Mix
import loom.core.Shelf
import loom.core.Song
import loom.core.ago
import loom.core.greeting
import loom.core.playedAt

private val TODAY = DateTimeFormatter.ofPattern("EEEE · MMM d", Locale.ENGLISH)
private val TILE_WIDTH = 148.dp

private val Shelf.heading get() = when (this) {
    Shelf.Added -> "Recently added"
    Shelf.MostPlayed -> "Most played"
    Shelf.Rediscover -> "Rediscover"
    Shelf.Random -> "Random picks"
}

private val Shelf.all: Route? get() = when (this) {
    Shelf.Added -> Route.Albums(AlbumSource.Sorted(AlbumList.Added))
    Shelf.MostPlayed -> Route.Albums(AlbumSource.Sorted(AlbumList.MostPlayed))
    Shelf.Rediscover -> Route.Favorites
    Shelf.Random -> null
}

/** The name of the app and the way to the settings, on the pages that open from a tab. */
@Composable
fun AppBar(actions: @Composable RowScope.() -> Unit = {}) {
    val nav = LocalActions.current.nav
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Glyph(R.drawable.ic_logo, size = 26.dp, tint = Green)
        Text("Loom", Modifier.weight(1f).padding(start = 8.dp), style = Type.button.copy(fontSize = Type.body.fontSize))
        actions()
        IconAction(R.drawable.ic_settings_02, "Settings") { nav.open(Route.Settings) }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(graph: Graph) {
    val nav = LocalActions.current.nav
    val page by graph.home.current.collectAsState()
    val found by graph.forYou.suggestions.collectAsState()
    val stars by graph.library.starredIds.collectAsState()
    val recap by graph.recaps.current.collectAsState()
    val remote by graph.playback.remote.collectAsState()
    val parked by graph.playback.parked.collectAsState()
    // On a new phone the history may still be on its way.
    val heard by graph.plays.changes.collectAsState()
    LaunchedEffect(Unit) { graph.home.open() }
    LaunchedEffect(Unit) { graph.forYou.open() }
    LaunchedEffect(heard) { graph.recaps.open() }
    val scope = rememberCoroutineScope()
    var pulled by remember { mutableStateOf(false) }
    val now = remember(page) { ZonedDateTime.now() }
    val mixes = found.mixes.filter { it.songs.isNotEmpty() }
    Column(Modifier.fillMaxSize()) {
        AppBar()
        PullToRefreshBox(pulled, {
            scope.launch {
                pulled = true
                graph.home.open(all = true)
                pulled = false
            }
        }, Modifier.fillMaxSize()) {
            LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 20.dp)) {
                item("greeting") {
                    Column(Modifier.padding(start = 20.dp, end = 20.dp, top = 8.dp, bottom = 12.dp)) {
                        Text(TODAY.format(now).uppercase(Locale.ENGLISH), style = Type.label, color = palette.muted)
                        Text(greeting(now.hour), style = Type.title)
                    }
                }
                remote?.let { queue ->
                    item("remote") {
                        QueueCard(
                            "From ${queue.changedBy?.replaceFirstChar(Char::uppercase)}", queue.entry[queue.currentIndex],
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
                recap?.let { item("recap") { Box(Modifier.padding(start = 20.dp, end = 20.dp, bottom = 12.dp)) { RecapCard(it) { nav.recap = true } } } }
                val home = page.data
                home?.featured?.let { item("featured") { Featured(it) } }
                if (!home?.recent.isNullOrEmpty()) {
                    item("recent") { Heading("Jump back in") }
                    items(home.recent, { "recent/${it.id}" }) { album -> AlbumRow(album, album.playedAt?.let { ago(it, now) }) }
                }
                if (mixes.isNotEmpty() || stars.isNotEmpty()) item("mixes") { MadeForYou(mixes, stars.isNotEmpty()) }
                if (!home?.onThisDay.isNullOrEmpty()) item("anniversaries") {
                    Heading("On this day")
                    Tiles(home.onThisDay, { it.album.id }) { AlbumTile(it.album, Modifier.width(TILE_WIDTH), note = if (it.years == 1) "1 year ago today" else "${it.years} years ago today") }
                }
                home?.shelves.orEmpty().forEach { (shelf, albums) -> shelf(shelf, albums, nav::open) }
                if (home == null || home.isEmpty) item("state") {
                    when {
                        page.loading -> Busy()
                        page.error != null -> Failed(page.error) { scope.launch { graph.home.open(all = true) } }
                        else -> Notice("Your library is empty. Add music to your server and it will appear here.")
                    }
                }
            }
        }
    }
}

private fun LazyListScope.shelf(shelf: Shelf, albums: List<Album>, open: (Route) -> Unit) = item(shelf) {
    Heading(shelf.heading, shelf.all?.let { { open(it) } })
    Tiles(albums, { it.id }) { AlbumTile(it, Modifier.width(TILE_WIDTH)) }
}

@Composable
private fun MadeForYou(mixes: List<Mix>, favorites: Boolean) {
    val nav = LocalActions.current.nav
    Heading("Made for you")
    LazyRow(contentPadding = SIDES, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        if (favorites) item("favorites") {
            Tile("Favorites", "Songs with a heart", Modifier.width(TILE_WIDTH), { nav.open(Route.Favorites) }) { Picture(R.drawable.mix_favorites, it, TILE) }
        }
        items(mixes, { it.id }) { mix -> Tile(mix.name, mix.note, Modifier.width(TILE_WIDTH), { nav.open(Route.MixPage(mix.id)) }) { MixCover(mix, it, TILE) } }
    }
}

private val SIDES = PaddingValues(horizontal = 20.dp)

@Composable
private fun <T> Tiles(all: List<T>, key: (T) -> Any, tile: @Composable (T) -> Unit) =
    LazyRow(contentPadding = SIDES, horizontalArrangement = Arrangement.spacedBy(14.dp)) { items(all, key) { tile(it) } }

@Composable
private fun Heading(text: String, onAll: (() -> Unit)? = null) =
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp, top = 18.dp).heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(text, Modifier.weight(1f), style = Type.heading.copy(fontSize = Type.button.fontSize * 1.3f))
        if (onAll != null) Text(
            "See all", Modifier.clip(RoundedCornerShape(10.dp)).clickable(role = Role.Button, onClick = onAll).padding(horizontal = 12.dp, vertical = 12.dp),
            style = Type.small, color = palette.muted,
        )
    }

@Composable
private fun Featured(album: Album) {
    val actions = LocalActions.current
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 4.dp).clip(RoundedCornerShape(16.dp)).clickable { actions.nav.open(Route.AlbumPage(album.id)) },
        horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Cover(album.coverArt, 148.dp, shape = TILE, icon = R.drawable.ic_disc_3, large = true)
        Column(Modifier.weight(1f)) {
            Text("FEATURED TODAY", style = Type.label, color = palette.muted)
            Text(album.name, Modifier.padding(top = 4.dp), style = Type.heading, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Line(listOfNotNull(album.artist, album.year?.takeIf { it > 0 }?.toString()).joinToString(" · "), Type.small, palette.muted)
            Row(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                BigButton("Play", icon = R.drawable.ic_play, small = true) { actions.withAlbum(album.id) { actions.play(it, 0, album.name) } }
                IconAction(R.drawable.ic_shuffle, "Shuffle", Modifier.size(40.dp).border(1.dp, palette.border, RoundedCornerShape(24.dp)), size = 18.dp) {
                    actions.withAlbum(album.id) { actions.shuffle(it, album.name) }
                }
            }
        }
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
        Cover(song.coverArt, 44.dp, icon = song.icon)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Line(from, Type.small, palette.muted)
            Line(song.title)
            Line(song.subtitle, Type.small, palette.muted)
        }
        BigButton(action, small = true, onClick = onAccept)
        Box(Modifier) { IconAction(R.drawable.ic_add_01, "Dismiss", Modifier.rotated45(), size = 18.dp, tint = palette.muted, onClick = onDismiss) }
    }
}

