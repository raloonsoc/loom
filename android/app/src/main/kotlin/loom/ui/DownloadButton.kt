package loom.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.ListProgress
import loom.core.ofAlbum

/** [what] is the kind of thing it downloads. */
@Composable
fun DownloadButton(progress: ListProgress?, what: String, onDownload: () -> Unit, onOptions: () -> Unit) = when {
    progress == null -> RoundAction(R.drawable.ic_download, "Download $what", side = 48.dp, back = palette.veil, edge = Color.Transparent, onClick = onDownload)
    !progress.complete -> Ring(progress.done.toFloat() / progress.total, size = 48.dp, icon = R.drawable.ic_download, label = "Downloading", tint = palette.accent, onClick = onOptions)
    else -> Ring(1f, size = 48.dp, icon = R.drawable.ic_tick_02, label = "Downloaded", tint = palette.accent, onClick = onOptions)
}

val ListProgress.text get() = "${"%,d".format(done)} of ${"%,d".format(total)}"

/** Null if the album is not downloaded. */
@Composable
fun progressOf(graph: Graph, album: Album): ListProgress? {
    val downloads = graph.downloads.current.collectAsState()
    val progress by remember(album) {
        derivedStateOf { downloads.value.lists.run { keys.ofAlbum(graph.library.idsOf(album)).firstOrNull()?.let(::get) } }
    }
    return progress
}
