package loom.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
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
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale
import loom.Graph
import loom.R
import loom.core.Mix
import loom.core.SearchResult
import loom.core.Song
import loom.data.ForYou
import loom.data.Loaded

/** The pictures of the lists that are not about an artist. */
fun mixPicture(id: String): Int? = when (id) {
    ForYou.REPEAT -> R.drawable.mix_repeat
    ForYou.FORGOTTEN -> R.drawable.mix_forgotten
    else -> null
}

private val LABELS = listOf(Color(0xFFC2410C), Color(0xFF1D4ED8), Color(0xFF6D28D9), Color(0xFF0F766E))

@Composable
fun MixCover(mix: Mix, modifier: Modifier, shape: Shape) {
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
fun Picture(id: Int, modifier: Modifier, shape: Shape) = Image(painterResource(id), null, modifier.clip(shape), contentScale = ContentScale.Crop)

@Composable
fun MixScreen(graph: Graph, id: String) {
    val actions = LocalActions.current
    val found by graph.forYou.suggestions.collectAsState()
    LaunchedEffect(Unit) { graph.forYou.open() }
    val mix = found.mixes.find { it.id == id }
    val songs = mix?.songs
    val title = mix?.name.orEmpty()
    val picture = mixPicture(id)
    LitPage(graph, if (picture != null) rememberPictureColors(picture) else rememberCoverColors(mix?.cover)) {
        SongsPage(
            graph, title, songs,
            when (id) {
                ForYou.REPEAT -> "Songs you play again and again will appear here."
                ForYou.FORGOTTEN -> "Songs you loved and haven't played for a while will appear here."
                else -> "Nothing here for now."
            },
            "Search in this list", waiting = { if (found.ready) Notice("This list is gone. There are new ones in Listen now.") else Busy() },
            buttons = {
                if (!songs.isNullOrEmpty()) IconAction(R.drawable.ic_play_list_add, "Save as playlist") {
                    val day = LocalDate.now().format(DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH))
                    actions.nav.sheet = Sheet.NameList(songs = songs, name = "$title · $day")
                }
            },
        ) {
            if (mix != null) SongsHead(title, listOfNotNull(mix.note, songs?.takeIf { it.isNotEmpty() }?.let { count(it.size, "song") }), songs.orEmpty()) { modifier, shape ->
                MixCover(mix, modifier, shape)
            }
        }
    }
}

@Composable
fun FavoritesScreen(graph: Graph) = LitPage(graph, rememberPictureColors(R.drawable.mix_favorites)) {
    val list = rememberLazyListState()
    Column(Modifier.fillMaxSize()) {
        SongsBar("Favorites", list, buttons = null)
        Favorites(graph, list) { songs, _, _ ->
            SongsHead("Favorites", listOf(count(songs.size, "song")), songs) { modifier, shape -> Picture(R.drawable.mix_favorites, modifier, shape) }
        }
    }
}

@Composable
fun Favorites(graph: Graph, state: LazyListState = rememberLazyListState(), head: @Composable (songs: List<Song>, play: () -> Unit, shuffle: () -> Unit) -> Unit) {
    val actions = LocalActions.current
    var attempt by remember { mutableIntStateOf(0) }
    val found by remember(attempt) { graph.library.favourites() }.collectAsState(Loaded())
    val stars by graph.library.starredIds.collectAsState()
    val all = found.data ?: return if (found.error != null) Failed(found.error) { attempt++ } else Busy()
    val songs = remember(all, stars) { all.song.filter { it.id in stars } }
    val rest = remember(all, stars) { SearchResult(all.artist.filter { it.id in stars }, all.album.filter { it.id in stars }) }
    LazyColumn(Modifier.fillMaxSize(), state, contentPadding = pagePadding()) {
        item("head") { head(songs, { actions.play(songs, 0, "Favorites") }, { actions.shuffle(songs, "Favorites") }) }
        if (songs.isEmpty() && rest.isEmpty) item { Notice("Songs, albums and artists you mark with a heart appear here.") }
        itemsIndexed(songs, { _, s -> s.id }) { i, song -> SongRow(graph, song) { actions.play(songs, i, "Favorites") } }
        others(rest)
    }
}
