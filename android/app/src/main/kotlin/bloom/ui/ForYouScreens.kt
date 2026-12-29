package bloom.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import bloom.Graph
import bloom.R
import bloom.core.Mix
import bloom.data.ForYou
import bloom.data.Loaded
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

/** The pictures of the lists that are not about an artist. */
fun mixPicture(id: String): Int? = when (id) {
    ForYou.REPEAT -> R.drawable.mix_repeat
    ForYou.FORGOTTEN -> R.drawable.mix_forgotten
    else -> null
}

private val LABELS = listOf(Color(0xFFC2410C), Color(0xFF1D4ED8), Color(0xFF6D28D9), Color(0xFF0F766E))

@Composable
private fun MixCover(mix: Mix, modifier: Modifier, shape: Shape) {
    val picture = mixPicture(mix.id)
    if (picture != null) return Picture(picture, modifier, shape)
    Box(modifier) {
        CoverBox(mix.cover, Modifier.fillMaxSize(), shape, large = true)
        val number = mix.name.takeLastWhile(Char::isDigit).toIntOrNull() ?: 1
        Text(
            mix.name, Modifier.align(Alignment.BottomStart).padding(8.dp).background(LABELS[(number - 1).mod(LABELS.size)], RoundedCornerShape(8.dp))
                .padding(horizontal = 9.dp, vertical = 4.dp),
            style = Type.label, color = Color.White,
        )
    }
}

@Composable
private fun Picture(id: Int, modifier: Modifier, shape: Shape) = Image(painterResource(id), null, modifier.clip(shape), contentScale = ContentScale.Crop)

@Composable
fun ForYouScreen(graph: Graph) {
    val nav = LocalActions.current.nav
    val found by graph.forYou.suggestions.collectAsState()
    var attempt by remember { mutableIntStateOf(0) }
    val favorites by remember { graph.library.favourites() }.collectAsState(Loaded())
    LaunchedEffect(attempt) { graph.forYou.open() }
    val recap by graph.recaps.current.collectAsState()
    // On a new phone the history may still be on its way.
    val heard by graph.plays.changes.collectAsState()
    LaunchedEffect(heard) { graph.recaps.open() }
    val columns = if (LocalConfiguration.current.screenWidthDp < 600) 2 else 4
    LazyVerticalGrid(
        GridCells.Fixed(columns), Modifier.fillMaxSize(), contentPadding = PaddingValues(start = 20.dp, end = 20.dp, bottom = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(16.dp), verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item("title", { GridItemSpan(maxLineSpan) }) { Text("For you", Modifier.padding(top = 12.dp), style = Type.title) }
        recap?.let { item("recap", { GridItemSpan(maxLineSpan) }) { RecapCard(it) { nav.recap = true } } }
        item("favorites") {
            Tile("Favorites", favorites.data?.let { count(it.song.size, "song") } ?: "Songs with a heart", { nav.open(Route.Favorites) }) {
                Picture(R.drawable.mix_favorites, it, TILE)
            }
        }
        items(found.mixes, { it.id }) { mix ->
            Tile(mix.name, mix.note, { nav.open(Route.MixPage(mix.id)) }) { MixCover(mix, it, TILE) }
        }
        if (found.mixes.isEmpty()) item("wait", { GridItemSpan(maxLineSpan) }) {
            if (!found.ready) Busy() else Notice("Your mixes are made from your music. Connect once to get started.", action = "Try again") { attempt++ }
        }
    }
}

private val TILE = RoundedCornerShape(14.dp)

@Composable
private fun Tile(title: String, note: String, onClick: () -> Unit, cover: @Composable (Modifier) -> Unit) =
    Column(Modifier.clip(RoundedCornerShape(14.dp, 14.dp, 2.dp, 2.dp)).clickable(onClick = onClick)) {
        cover(Modifier.fillMaxWidth().aspectRatio(1f))
        Line(title, modifier = Modifier.padding(top = 8.dp))
        Line(note, Type.small, palette.muted)
    }

@Composable
fun MixScreen(graph: Graph, id: String) {
    val actions = LocalActions.current
    val found by graph.forYou.suggestions.collectAsState()
    LaunchedEffect(Unit) { graph.forYou.open() }
    val mix = found.mixes.find { it.id == id }
    val songs = mix?.songs
    val title = mix?.name.orEmpty()
    SongsPage(
        graph, title, songs,
        when (id) {
            ForYou.REPEAT -> "Songs you play again and again will appear here."
            ForYou.FORGOTTEN -> "Songs you loved and haven't played for a while will appear here."
            else -> "Nothing here for now."
        },
        "Search in this list", waiting = { if (found.ready) Notice("This list is gone. There are new ones in For you.") else Busy() },
        buttons = {
            if (!songs.isNullOrEmpty()) IconAction(R.drawable.ic_play_list_add, "Save as playlist") {
                val day = LocalDate.now().format(DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH))
                actions.nav.sheet = Sheet.NameList(songs = songs, name = "$title · $day")
            }
        },
    ) {
        if (mix != null) Head(
            null, title, listOfNotNull(mix.note, songs?.takeIf { it.isNotEmpty() }?.let { count(it.size, "song") }).joinToString(" · "),
            R.drawable.ic_playlist_01, !songs.isNullOrEmpty(),
            { actions.play(songs.orEmpty(), 0, title) }, { actions.shuffle(songs.orEmpty(), title) },
            picture = { MixCover(mix, Modifier.size(168.dp), RoundedCornerShape(16.dp)) },
        ) { }
    }
}

@Composable
fun FavoritesScreen(graph: Graph) {
    val actions = LocalActions.current
    var attempt by remember { mutableIntStateOf(0) }
    val found by remember(attempt) { graph.library.favourites() }.collectAsState(Loaded())
    val stars by graph.library.starredIds.collectAsState()
    val all = found.data
    val songs = remember(all, stars) { all?.song.orEmpty().filter { it.id in stars } }
    Column(Modifier.fillMaxSize()) {
        TopBar(actions.nav::back)
        LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = 12.dp)) {
            item {
                Head(
                    null, "Favorites", if (all == null) "" else count(songs.size, "song"), R.drawable.ic_favourite, songs.isNotEmpty(),
                    { actions.play(songs, 0, "Favorites") }, { actions.shuffle(songs, "Favorites") },
                    picture = { Picture(R.drawable.mix_favorites, Modifier.size(168.dp), RoundedCornerShape(16.dp)) },
                ) { }
            }
            when {
                all == null -> item { if (found.error != null) Failed(found.error) { attempt++ } else Busy() }
                all.isEmpty -> item { Notice("Songs, albums and artists you mark with a heart appear here.") }
                else -> {
                    itemsIndexed(songs, { _, s -> s.id }) { i, song -> SongRow(graph, song) { actions.play(songs, i, "Favorites") } }
                    results(graph, all.copy(song = emptyList(), album = all.album.filter { it.id in stars }, artist = all.artist.filter { it.id in stars })) { }
                }
            }
        }
    }
}
