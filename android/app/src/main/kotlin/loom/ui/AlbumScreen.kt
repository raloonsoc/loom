package loom.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.io.IOException
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.Ground
import loom.core.SubsonicClient.StarKind
import loom.core.accentOf
import loom.core.pageOf
import loom.data.Loaded

/** How much of the cover above its title is left behind little by little. */
private val FADING = 110.dp

@Composable
fun AlbumScreen(graph: Graph, id: String) {
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.album(id) }.collectAsState(Loaded())
    val album = loaded.data
    val ground = if (palette.dark) Ground.Dark else Ground.Light
    val colors = rememberCoverColors(album?.coverArt)
    val (tint, accent) = remember(colors, ground) {
        val tint = pageOf(colors.orEmpty(), ground)
        Color(tint) to Color(accentOf(colors.orEmpty(), ground, tint) ?: ground.green)
    }
    val page = animateColorAsState(tint, tween(FADE), label = "page")
    val lit = animateColorAsState(accent, tween(FADE), label = "accent")
    val around = palette
    val own = remember(around, tint, lit) { around.on(tint, lit) }
    // Also behind the player and the buttons of the system.
    val covered = LocalCovered.current
    DisposableEffect(covered, page) {
        covered.page = page
        onDispose { if (covered.page === page) covered.page = null }
    }
    CompositionLocalProvider(LocalPalette provides own) { AlbumPage(graph, id, album, loaded.error, page) { attempt++ } }
}

@Composable
private fun AlbumPage(graph: Graph, id: String, album: Album?, error: IOException?, page: State<Color>, onRetry: () -> Unit) {
    val nav = LocalActions.current.nav
    BoxWithConstraints(Modifier.fillMaxSize()) {
        // On its side, a phone would show nothing else.
        val high = minOf(maxWidth, maxHeight * 0.6f)
        val list = rememberLazyListState()
        val end = with(LocalDensity.current) { (high * 0.8f).roundToPx() }
        val passed by remember(end) { derivedStateOf { list.firstVisibleItemIndex > 0 || list.firstVisibleItemScrollOffset > end } }
        if (album == null) Box(Modifier.statusBarsPadding().padding(top = 56.dp)) {
            if (error != null) Failed(error, onRetry) else Busy()
        } else AlbumSongs(graph, album, list, high, page)
        AlbumBar(graph, id, album, passed || album == null, page, nav)
    }
}

@Composable
private fun AlbumSongs(graph: Graph, album: Album, list: LazyListState, high: Dp, page: State<Color>) {
    val actions = LocalActions.current
    val songs = album.song
    val discs = remember(songs) { songs.distinctBy { it.disc }.size > 1 }
    LazyColumn(Modifier.fillMaxSize(), list, contentPadding = pagePadding()) {
        item("head") {
            AlbumHead(album, high, page)
            PlayRow(songs.isNotEmpty(), { actions.play(songs, 0, album.name) }, { actions.shuffle(songs, album.name) })
        }
        itemsIndexed(songs, { i, s -> "${s.id}/$i" }) { i, song ->
            if (discs && (i == 0 || songs[i - 1].disc != song.disc)) Section("Disc ${song.disc}")
            // Only who is not the artist of the whole album has to be said.
            SongRow(graph, song, subtitle = song.subtitle.takeIf { it != album.artist }, number = song.number, showCover = false) { actions.play(songs, i, album.name) }
        }
    }
}

/** The cover from edge to edge, that turns into the page under the title. */
@Composable
private fun AlbumHead(album: Album, high: Dp, page: State<Color>) = Box(Modifier.fillMaxWidth().heightIn(min = high + 12.dp), Alignment.BottomStart) {
    CoverBox(album.coverArt, Modifier.align(Alignment.TopStart).fillMaxWidth().height(high), RectangleShape, R.drawable.ic_disc_3, large = true, iconSize = 96.dp)
    val facts = buildAnnotatedString {
        album.artist?.let { withStyle(SpanStyle(palette.text, fontWeight = FontWeight.SemiBold)) { append(it) } }
        val rest = listOfNotNull(album.year?.takeIf { it > 0 }?.toString(), count(album.song.size, "song"), clockLong(album.song.sumOf { it.duration }))
        rest.forEach { append(if (length == 0) it else " · $it") }
    }
    Column(
        Modifier.statusBarsPadding().padding(top = 56.dp + FADING / 2).fillMaxWidth().drawBehind {
            val above = FADING.toPx()
            val whole = above + size.height
            val edge = above / whole
            val color = page.value
            val fade = Brush.verticalGradient(
                0f to color.copy(alpha = 0f), edge * 0.55f to color.copy(alpha = 0.4f), edge to color.copy(alpha = 0.84f), edge + (1 - edge) * 0.55f to color,
                startY = -above, endY = size.height,
            )
            drawRect(fade, Offset(0f, -above), Size(size.width, whole))
        }.padding(start = 20.dp, end = 20.dp, bottom = 12.dp),
    ) {
        Text(album.name, Modifier.semantics { heading() }, style = Type.greeting, maxLines = 4, overflow = TextOverflow.Ellipsis)
        Text(facts, Modifier.padding(top = 4.dp), style = Type.body, color = palette.muted)
    }
}

/** Over the cover at first, and over the songs once it has [passed]. */
@Composable
private fun AlbumBar(graph: Graph, id: String, album: Album?, passed: Boolean, page: State<Color>, nav: Nav) {
    val actions = LocalActions.current
    val stars by graph.library.starredIds.collectAsState()
    val panel = rememberPanel(album?.coverArt, Ground.Dark)
    val solid = animateFloatAsState(if (passed) 1f else 0f, label = "bar")
    Row(
        Modifier.fillMaxWidth().drawBehind {
            // The clock has to be read over any cover.
            drawRect(Brush.verticalGradient(listOf(page.value.copy(alpha = 0.6f), page.value.copy(alpha = 0f))))
            drawRect(page.value, alpha = solid.value)
        }.statusBarsPadding().padding(horizontal = 18.dp, vertical = 4.dp),
        Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
    ) {
        RoundAction(R.drawable.ic_arrow_left_01, "Back", tint = ON_COVER, back = panel.color, onClick = nav::back)
        Box(Modifier.weight(1f)) {
            if (passed && album != null) Line(album.name, Type.item.copy(fontWeight = FontWeight.SemiBold), modifier = Modifier.graphicsLayer { alpha = solid.value })
        }
        if (album != null) Row(Modifier.height(44.dp).background(panel.color, CircleShape).border(1.dp, ON_COVER.copy(alpha = 0.08f), CircleShape), verticalAlignment = Alignment.CenterVertically) {
            // The heart may be in another of its parts.
            val marked = album.ids.find { it in stars } ?: id
            val on = marked in stars
            IconAction(
                if (on) R.drawable.ic_favourite_filled else R.drawable.ic_favourite, if (on) "Remove from favorites" else "Add to favorites",
                tint = if (on) HEART else ON_COVER,
            ) { actions.star(marked, StarKind.Album) }
            IconAction(R.drawable.ic_more_horizontal, "Album options", tint = ON_COVER) { nav.sheet = Sheet.OfAlbum(album) }
        }
    }
}

/** The red of the dark theme: it is always on a dark panel. */
private val HEART = Color(0xFFFF4B5F)
