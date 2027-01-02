package loom.ui

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.DownloadKey
import loom.core.ListProgress
import loom.core.Playlist
import loom.core.lastFirst

/** The albums and playlists on the phone, the last one first. */
@Composable
fun rememberDownloaded(graph: Graph): List<DownloadKey> {
    val state by graph.downloads.current.collectAsState()
    val playlists by graph.library.playlists.collectAsState()
    return remember(state.lists.keys, state.heads, playlists.data) {
        state.lists.keys.lastFirst(state.heads.mapValues { it.value.added }, playlists.data.orEmpty().map { it.id })
    }
}

@Composable
fun Downloaded(graph: Graph) {
    val lists = rememberDownloaded(graph)
    LazyColumn(Modifier.fillMaxSize(), contentPadding = pagePadding()) {
        if (lists.isEmpty()) item { NothingDownloaded() }
        items(lists, { it.stored }) { DownloadedRow(graph, it) }
    }
}

@Composable
fun NothingDownloaded() = Text(
    "Open an album or a playlist and tap the download button to keep it on this phone.",
    Modifier.padding(horizontal = 20.dp, vertical = 6.dp), style = Type.body, color = palette.muted,
)

@Composable
fun DownloadedRow(graph: Graph, key: DownloadKey) {
    val state by graph.downloads.current.collectAsState()
    val progress = state.lists[key] ?: return
    val head = state.heads[key]
    val nav = LocalActions.current.nav
    when (key.kind) {
        DownloadKey.Kind.Album -> {
            val album = Album(key.id, head?.title.orEmpty(), head?.artist, coverArt = head?.cover)
            Listed(album.name, album.artist, album.coverArt, R.drawable.ic_disc_3, progress, { nav.open(Route.AlbumPage(album.id)) }) { nav.sheet = Sheet.OfAlbum(album) }
        }
        DownloadKey.Kind.Playlist -> {
            val playlists by graph.library.playlists.collectAsState()
            val listed = playlists.data?.find { it.id == key.id }
            // It may be gone from the server, and it still takes up room here.
            val saved by produceState(Playlist(key.id, head?.title.orEmpty(), coverArt = head?.cover), key, listed == null) {
                if (listed == null) graph.library.knownPlaylist(key.id)?.let { value = it.copy(entry = emptyList()) }
            }
            val list = listed ?: saved
            Listed(list.name, "Playlist", list.coverArt, R.drawable.ic_playlist_01, progress, { nav.open(Route.PlaylistPage(list.id, list.name)) }) { nav.sheet = Sheet.OfPlaylist(list) }
        }
    }
}

@Composable
private fun Listed(name: String, by: String?, cover: String?, icon: Int, progress: ListProgress, onOpen: () -> Unit, onOptions: () -> Unit) = ItemRow(
    name, if (progress.complete) listOfNotNull(by, count(progress.total, "song"), bytes(progress.bytes)).joinToString(" · ") else progress.text,
    onClick = onOpen, downloaded = progress.complete, cover = { Cover(cover, 44.dp, icon = icon) },
) { IconAction(R.drawable.ic_more_horizontal, "Options for $name", size = 20.dp, tint = palette.muted, onClick = onOptions) }
