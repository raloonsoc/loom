package loom.ui

import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.AlbumList
import loom.core.AlbumSource
import loom.core.Ground
import loom.core.Mix
import loom.core.Shelf
import loom.core.Song
import loom.core.greeting

private val TODAY = DateTimeFormatter.ofPattern("EEEE, MMM d", Locale.ENGLISH)
private val TILE_WIDTH = 150.dp

private const val LARGE_TEXT = 1.5f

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
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 18.dp, top = 6.dp), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
        Glyph(R.drawable.ic_logo, size = 34.dp, tint = Green)
        Text("Loom", Modifier.weight(1f).padding(start = 5.dp), style = Type.artist.copy(fontWeight = FontWeight.Bold))
        actions()
        RoundAction(R.drawable.ic_settings_02, "Settings") { nav.open(Route.Settings) }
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
    val large = LocalDensity.current.fontScale >= LARGE_TEXT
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
            LazyColumn(Modifier.fillMaxSize(), contentPadding = pagePadding()) {
                item("greeting") {
                    Column(Modifier.padding(start = 20.dp, end = 20.dp, top = 10.dp, bottom = 16.dp)) {
                        Text(TODAY.format(now), style = Type.small.copy(fontSize = Type.button.fontSize, fontWeight = FontWeight.Medium), color = palette.muted)
                        Text(greeting(now.hour), Modifier.padding(top = 2.dp), style = Type.greeting)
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
                    // Very large text needs the whole width.
                    items(home.recent.chunked(if (large) 1 else 2), { "recent/${it.first().id}" }) { albums -> RecentRow(albums, if (large) 1 else 2) }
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
        Text(text, Modifier.weight(1f), style = Type.shelf)
        if (onAll != null) Text(
            "See all", Modifier.clip(RoundedCornerShape(10.dp)).clickable(role = Role.Button, onClick = onAll).padding(horizontal = 12.dp, vertical = 12.dp),
            style = Type.small, color = palette.muted,
        )
    }

/** Two albums side by side, each as wide as if the row was full. */
@Composable
private fun RecentRow(albums: List<Album>, columns: Int) {
    val nav = LocalActions.current.nav
    val shape = RoundedCornerShape(20.dp)
    Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 8.dp), Arrangement.spacedBy(8.dp)) {
        albums.forEach { album ->
            Row(
                Modifier.weight(1f).clip(shape).background(palette.veil)
                    .combinedClickable(onLongClick = { nav.sheet = Sheet.OfAlbum(album) }) { nav.open(Route.AlbumPage(album.id)) }
                    .heightIn(min = 60.dp).padding(start = 7.dp, top = 7.dp, end = 10.dp, bottom = 7.dp),
                Arrangement.spacedBy(10.dp), Alignment.CenterVertically,
            ) {
                Cover(album.coverArt, 46.dp, shape = RoundedCornerShape(14.dp), icon = R.drawable.ic_disc_3)
                Column(Modifier.weight(1f)) {
                    Line(album.name, Type.button)
                    Line(album.artist.orEmpty(), Type.small, palette.muted)
                }
            }
        }
        repeat(columns - albums.size) { Spacer(Modifier.weight(1f)) }
    }
}

private val ON_COVER = Color(0xFFF5F5F7)
private val INK = Color(0xFF0D0D0F)

@Composable
private fun Featured(album: Album) = BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 20.dp)) {
    val nav = LocalActions.current.nav
    val shape = RoundedCornerShape(34.dp)
    // The buttons go under the title when they would leave it no space.
    val narrow = maxWidth / LocalDensity.current.fontScale < 300.dp
    // Dark in both themes, like the picture it is on.
    val panel = rememberPanel(album.coverArt, Ground.Dark)
    Box(
        Modifier.fillMaxWidth().heightIn(min = 270.dp).shadow(16.dp, shape).clip(shape).clickable { nav.open(Route.AlbumPage(album.id)) },
        contentAlignment = Alignment.BottomCenter,
    ) {
        CoverBox(album.coverArt, Modifier.matchParentSize(), shape, R.drawable.ic_disc_3, large = true, iconSize = 96.dp)
        val inside = RoundedCornerShape(26.dp)
        val box = Modifier.padding(start = 10.dp, top = 120.dp, end = 10.dp, bottom = 10.dp).fillMaxWidth()
            .background(panel.color, inside).border(1.dp, ON_COVER.copy(alpha = 0.08f), inside).padding(start = 18.dp, top = 12.dp, end = 12.dp, bottom = 12.dp)
        if (narrow) Column(box, Arrangement.spacedBy(12.dp)) {
            FeaturedText(album, Modifier.fillMaxWidth())
            FeaturedButtons(album, panel)
        } else Row(box, Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            FeaturedText(album, Modifier.weight(1f))
            FeaturedButtons(album, panel)
        }
    }
}

@Composable
private fun FeaturedText(album: Album, modifier: Modifier) = Column(modifier) {
    val soft = ON_COVER.copy(alpha = 0.86f)
    Text("Featured today", style = Type.small.copy(fontWeight = FontWeight.Medium), color = soft)
    Text(album.name, style = Type.heading, color = ON_COVER, maxLines = 2, overflow = TextOverflow.Ellipsis)
    Line(listOfNotNull(album.artist, album.year?.takeIf { it > 0 }?.toString()).joinToString(" · "), Type.small, soft)
}

@Composable
private fun FeaturedButtons(album: Album, panel: PanelColors) = Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
    val actions = LocalActions.current
    RoundAction(R.drawable.ic_shuffle, "Shuffle ${album.name}", side = 48.dp, tint = ON_COVER, back = panel.chosen, edge = Color.Transparent) {
        actions.withAlbum(album.id) { actions.shuffle(it, album.name) }
    }
    val touches = remember { MutableInteractionSource() }
    Row(
        Modifier.clip(roundShape(touches, 48.dp)).background(ON_COVER)
            .clickable(touches, LocalIndication.current, onClickLabel = "Play ${album.name}", role = Role.Button) { actions.withAlbum(album.id) { actions.play(it, 0, album.name) } }
            .heightIn(min = 48.dp).padding(start = 16.dp, end = 20.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        Glyph(R.drawable.ic_play, size = 17.dp, tint = INK)
        Line("Play", Type.button.copy(fontSize = 16.sp, lineHeight = 20.sp), INK)
    }
}

@Composable
private fun QueueCard(from: String, song: Song, action: String, onAccept: () -> Unit, onDismiss: () -> Unit, modifier: Modifier) {
    val shape = RoundedCornerShape(20.dp)
    Row(
        modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, bottom = 12.dp).background(palette.surface, shape).border(1.dp, palette.border, shape)
            .padding(start = 10.dp, top = 8.dp, bottom = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Cover(song.coverArt, 44.dp, shape = RoundedCornerShape(13.dp), icon = song.icon)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp)) {
            Line(from, Type.small, palette.muted)
            Line(song.title)
            Line(song.subtitle, Type.small, palette.muted)
        }
        BigButton(action, small = true, onClick = onAccept)
        Box(Modifier) { IconAction(R.drawable.ic_add_01, "Dismiss", Modifier.rotated45(), size = 18.dp, tint = palette.muted, onClick = onDismiss) }
    }
}

