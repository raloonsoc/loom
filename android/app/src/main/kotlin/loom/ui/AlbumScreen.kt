package loom.ui

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.ListProgress
import loom.core.SubsonicClient.StarKind
import loom.data.Loaded

@Composable
fun AlbumScreen(graph: Graph, id: String) {
    var attempt by remember { mutableIntStateOf(0) }
    val loaded by remember(id, attempt) { graph.library.album(id) }.collectAsState(Loaded())
    val album = loaded.data
    PicturePage(
        album?.name, album?.coverArt,
        missing = { if (loaded.error != null) Failed(loaded.error) { attempt++ } else Busy() },
        buttons = { if (album != null) AlbumButtons(graph, id, album, it) },
    ) { list, high, page -> if (album != null) AlbumSongs(graph, album, list, high, page) }
}

@Composable
private fun AlbumSongs(graph: Graph, album: Album, list: LazyListState, high: Dp, page: State<Color>) {
    val actions = LocalActions.current
    val songs = album.song
    val progress = progressOf(graph, album)
    val discs = remember(songs) { songs.distinctBy { it.disc }.size > 1 }
    LazyColumn(Modifier.fillMaxSize(), list, contentPadding = pagePadding()) {
        item("head") {
            PictureHead(album.name, factsOf(album, progress), album.coverArt, R.drawable.ic_disc_3, high, page)
            PlayRow(songs.isNotEmpty(), { actions.play(songs, 0, album.name) }, { actions.shuffle(songs, album.name) }) {
                DownloadButton(progress, "album", { actions.download(album) }) { actions.nav.sheet = Sheet.OfAlbum(album) }
            }
        }
        itemsIndexed(songs, { i, s -> "${s.id}/$i" }) { i, song ->
            if (discs && (i == 0 || songs[i - 1].disc != song.disc)) Section("Disc ${song.disc}")
            // Only who is not the artist of the whole album has to be said.
            SongRow(graph, song, subtitle = song.subtitle.takeIf { it != album.artist }, number = song.number, showCover = false) { actions.play(songs, i, album.name) }
        }
    }
}

@Composable
private fun factsOf(album: Album, progress: ListProgress?): AnnotatedString = buildAnnotatedString {
    album.artist?.let { withStyle(SpanStyle(palette.text, fontWeight = FontWeight.SemiBold)) { append(it) } }
    val rest = if (progress != null && !progress.complete) listOf("Downloading ${progress.text}")
    else listOfNotNull(album.yearText, count(album.song.size, "song"), clockLong(album.song.sumOf { it.duration }))
    rest.forEach { append(if (length == 0) it else " · $it") }
}

@Composable
private fun AlbumButtons(graph: Graph, id: String, album: Album, panel: PanelColors) {
    val actions = LocalActions.current
    val stars by graph.library.starredIds.collectAsState()
    Pill(panel.color, ON_COVER.copy(alpha = 0.08f)) {
        // The heart may be in another of its parts.
        val marked = album.ids.find { it in stars } ?: id
        val on = marked in stars
        IconAction(
            if (on) R.drawable.ic_favourite_filled else R.drawable.ic_favourite, if (on) "Remove from favorites" else "Add to favorites",
            tint = if (on) HEART_ON_COVER else ON_COVER,
        ) { actions.star(marked, StarKind.Album) }
        IconAction(R.drawable.ic_more_horizontal, "Album options", tint = ON_COVER) { actions.nav.sheet = Sheet.OfAlbum(album) }
    }
}
