package loom.ui

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import loom.Graph
import loom.R
import loom.core.Episode
import loom.core.Show
import loom.core.Song
import loom.core.instant
import loom.data.Loaded

private val END = PaddingValues(bottom = 12.dp)

/** What stands in for a cover. */
val Song.icon get() = if (live) R.drawable.ic_radio_01 else if (episode) R.drawable.ic_mic_01 else R.drawable.ic_music_note_01

@Composable
private fun isCurrent(graph: Graph, song: Song?): Boolean {
    val queue by graph.playback.queue.collectAsState()
    return song != null && queue.current?.song?.id == song.id
}

@Composable
private fun Bars(graph: Graph) {
    val playing by graph.playback.playing.collectAsState()
    PlayingBars(playing, Modifier.padding(horizontal = 12.dp))
}

@Composable
fun RadioScreen(graph: Graph) = LibraryPage(
    "Radio", "No radio stations yet. Add them in your server's web interface.", graph.library::stations, { it.isEmpty() },
) { stations ->
    val actions = LocalActions.current
    LazyColumn(Modifier.fillMaxSize(), contentPadding = END) {
        items(stations, { it.id }) { station ->
            val now = isCurrent(graph, station)
            ItemRow(
                station.title, null, onClick = { actions.play(listOf(station), 0, "Radio") }, playing = now,
                cover = { Cover(null, 44.dp, icon = station.icon) },
            ) { if (now) Bars(graph) }
        }
    }
}

@Composable
fun PodcastsScreen(graph: Graph) {
    val nav = LocalActions.current.nav
    val newest by remember { graph.library.newestEpisodes() }.collectAsState(Loaded())
    LibraryPage("Podcasts", "No podcasts yet. Subscribe to them in your server's web interface.", graph.library::shows, { it.isEmpty() }) { shows ->
        LazyColumn(Modifier.fillMaxSize(), contentPadding = END) {
            val episodes = newest.data.orEmpty().map { it.from(shows) }
            if (episodes.isNotEmpty()) {
                item("newest") { Section("New episodes") }
                items(episodes, { "episode/${it.id}" }) { EpisodeRow(graph, it, "New episodes") }
            }
            item("shows") { Section("Shows") }
            items(shows, { "show/${it.id}" }) { show ->
                ItemRow(
                    show.title, show.description, onClick = { nav.open(Route.ShowPage(show)) },
                    cover = { Cover(show.coverArt, 44.dp, icon = R.drawable.ic_mic_01) },
                )
            }
        }
    }
}

@Composable
fun ShowScreen(graph: Graph, show: Show) = LibraryPage(show.title, "This show has no episodes yet.", { graph.library.episodes(show.id) }, { it.isEmpty() }) { episodes ->
    LazyColumn(Modifier.fillMaxSize(), contentPadding = END) { items(episodes, { it.id }) { EpisodeRow(graph, it, show.title) } }
}

private val DAY = DateTimeFormatter.ofLocalizedDate(FormatStyle.MEDIUM).withLocale(Locale.US)

@Composable
private fun EpisodeRow(graph: Graph, episode: Episode, source: String) {
    val actions = LocalActions.current
    val song = episode.song
    val now = isCurrent(graph, song)
    val day = remember(episode.published) { instant(episode.published)?.atZone(ZoneId.systemDefault())?.format(DAY) }
    ItemRow(
        episode.title, listOfNotNull(day, "Not downloaded".takeIf { song == null }).joinToString(" · ").ifEmpty { null },
        onClick = { if (song != null) actions.play(listOf(song), 0, source) else actions.say("This episode isn't downloaded on the server yet.") },
        onLongClick = song?.let { { actions.nav.sheet = Sheet.OfSong(it) } }, playing = now, enabled = song != null,
        cover = { Cover(song?.coverArt, 44.dp, icon = R.drawable.ic_mic_01) },
    ) {
        if (now) Bars(graph) else if (episode.duration > 0) Text(clock(episode.duration.toLong()), Modifier.padding(end = 12.dp), style = Type.digits, color = palette.muted)
    }
}
