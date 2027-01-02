package loom.ui

import android.content.Context
import android.graphics.Bitmap
import android.graphics.ImageDecoder
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import java.io.ByteArrayOutputStream
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import loom.Graph
import loom.R
import loom.core.Album
import loom.core.DownloadKey
import loom.core.Playlist
import loom.core.PlaylistSort
import loom.core.Song
import loom.core.SubsonicClient.StarKind

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun Sheets(graph: Graph, actions: Actions) {
    val nav = actions.nav
    // Lives here because the sheet is gone by the time the picture is chosen.
    var picking by remember { mutableStateOf<String?>(null) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        val id = picking
        if (uri != null && id != null) actions.attempt {
            graph.library.setCover(id, readImage(graph.app, uri))
            actions.say("Cover changed")
        }
    }
    val close = { nav.sheet = null }
    when (val sheet = nav.sheet) {
        null -> Unit
        is Sheet.NameList -> NameDialog(sheet.playlist?.name ?: sheet.name, if (sheet.playlist == null) "New playlist" else "Rename playlist", close) { name ->
            close()
            actions.attempt {
                if (sheet.playlist != null) graph.library.renamePlaylist(sheet.playlist.id, name)
                else {
                    graph.library.createPlaylist(name, sheet.songs)
                    actions.say("$name created")
                }
            }
        }
        is Sheet.DeleteList -> AlertDialog(
            close, containerColor = palette.surface,
            title = { Text("Delete ${sheet.playlist.name}?", style = Type.heading) },
            text = { Text("It will be deleted from the server for all your devices. The songs stay in your library.", style = Type.body, color = palette.muted) },
            dismissButton = { TextButton(close) { Text("Cancel", color = palette.text) } },
            confirmButton = {
                TextButton({
                    close()
                    if ((nav.route as? Route.PlaylistPage)?.id == sheet.playlist.id) nav.back()
                    actions.attempt {
                        graph.library.deletePlaylist(sheet.playlist.id)
                        actions.say("${sheet.playlist.name} deleted")
                    }
                }) { Text("Delete", color = palette.danger) }
            },
        )
        else -> ModalBottomSheet(
            close, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
            containerColor = palette.surface, contentColor = palette.text, shape = RoundedCornerShape(topStart = 26.dp, topEnd = 26.dp),
        ) {
            when (sheet) {
                is Sheet.OfSong -> SongMenu(graph, actions, sheet, close)
                is Sheet.OfPlaylist -> PlaylistMenu(graph, actions, sheet.playlist, close) {
                    picking = sheet.playlist.id
                    picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
                }
                is Sheet.OfAlbum -> AlbumMenu(graph, actions, sheet.album, close)
                Sheet.Order -> OrderMenu(graph, actions, close)
                is Sheet.AddTo -> AddTo(graph, actions, sheet.songs, close)
            }
        }
    }
}

@Composable
private fun Menu(content: @Composable () -> Unit) = Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 16.dp)) { content() }

@Composable
private fun Rule() = HorizontalDivider(Modifier.padding(horizontal = 20.dp, vertical = 8.dp), color = palette.border)

@Composable
private fun Choice(icon: Int, text: String, note: String? = null, onClick: () -> Unit) = Row(
    Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onClick).heightIn(min = 52.dp).padding(horizontal = 22.dp, vertical = 6.dp),
    horizontalArrangement = Arrangement.spacedBy(18.dp), verticalAlignment = Alignment.CenterVertically,
) {
    Glyph(icon, size = 20.dp)
    Column {
        Text(text, style = Type.item)
        if (note != null) Text(note, style = Type.small, color = palette.muted)
    }
}

@Composable
private fun SongMenu(graph: Graph, actions: Actions, sheet: Sheet.OfSong, close: () -> Unit) = Menu {
    val song = sheet.song
    val nav = actions.nav
    val stars by graph.library.starredIds.collectAsState()
    ItemRow(song.title, listOfNotNull(song.subtitle.takeIf { it.isNotBlank() }, song.album).distinct().joinToString(" · "), cover = { Cover(song.coverArt, 48.dp, icon = song.icon) }) {
        if (song.music) Heart(song.id in stars) { actions.star(song.id, StarKind.Song) }
    }
    Rule()
    Choice(R.drawable.ic_play, "Play next") { close(); actions.playNext(listOf(song)) }
    Choice(R.drawable.ic_queue_01, "Add to queue") { close(); actions.addToQueue(listOf(song)) }
    if (!song.music) return@Menu
    Choice(R.drawable.ic_play_list_add, "Add to playlist") { nav.sheet = Sheet.AddTo(listOf(song)) }
    if (sheet.playlist != null) Choice(R.drawable.ic_delete_02, "Remove from ${sheet.playlist.name}") { close(); actions.removeFrom(sheet.playlist, song, sheet.index) }
    song.albumPage?.let { Choice(R.drawable.ic_disc_3, "Go to album") { nav.open(Route.AlbumPage(it)) } }
    song.artistPage?.let { Choice(R.drawable.ic_user_02, "Go to artist") { nav.open(Route.ArtistPage(it)) } }
    val rejected by graph.forYou.hidden.collectAsState()
    if (rejected.any { it.id == song.id }) Choice(R.drawable.ic_refresh, "Suggest again") { close(); graph.forYou.hide(song, false) }
    else Choice(R.drawable.ic_not_interested, "Not interested", "It won't be suggested in For you") {
        close()
        graph.forYou.hide(song, true)
        actions.say("${song.title} won't be suggested", "Undo") { graph.forYou.hide(song, false) }
    }
}

@Composable
private fun AlbumMenu(graph: Graph, actions: Actions, album: Album, close: () -> Unit) = Menu {
    val nav = actions.nav
    val progress = progressOf(graph, album)
    val facts = listOfNotNull(album.artist, progress?.bytes?.takeIf { it > 0 }?.let(::bytes))
    ItemRow(album.name, facts.joinToString(" · "), downloaded = progress?.complete == true, cover = { Cover(album.coverArt, 48.dp, icon = R.drawable.ic_disc_3) })
    Rule()
    Choice(R.drawable.ic_play, "Play next") { close(); actions.withAlbum(album.id, actions::playNext) }
    Choice(R.drawable.ic_queue_01, "Add to queue") { close(); actions.withAlbum(album.id, actions::addToQueue) }
    Choice(R.drawable.ic_play_list_add, "Add to playlist") { close(); actions.withAlbum(album.id) { nav.sheet = Sheet.AddTo(it) } }
    if (progress == null) Choice(R.drawable.ic_download, "Download") { close(); actions.download(album) }
    else Choice(R.drawable.ic_delete_02, "Remove download", "Stays in your library") { close(); actions.removeDownload(album) }
    album.artistId?.let { Choice(R.drawable.ic_user_02, "Go to artist") { nav.open(Route.ArtistPage(it)) } }
}

@Composable
private fun PlaylistMenu(graph: Graph, actions: Actions, list: Playlist, close: () -> Unit, pickCover: () -> Unit) = Menu {
    val downloads by graph.downloads.current.collectAsState()
    val covers by graph.library.canChangeCovers.collectAsState()
    val progress = downloads.lists[DownloadKey.playlist(list.id)]
    val facts = listOfNotNull(count(list.songCount, "song"), progress?.bytes?.takeIf { it > 0 }?.let(::bytes))
    ItemRow(list.name, facts.joinToString(" · "), downloaded = progress?.complete == true, cover = { Cover(list.coverArt, 48.dp, icon = R.drawable.ic_playlist_01) })
    Rule()
    Choice(R.drawable.ic_play, "Play next") { close(); actions.withPlaylist(list.id, actions::playNext) }
    Choice(R.drawable.ic_queue_01, "Add to queue") { close(); actions.withPlaylist(list.id, actions::addToQueue) }
    if (progress == null) Choice(R.drawable.ic_download, "Download") { close(); actions.download(list) }
    else Choice(R.drawable.ic_delete_02, "Remove download", "Stays in your playlists") { close(); actions.removeDownload(list) }
    // From its own page, songs are added with a button of the bar.
    val here = (actions.nav.route as? Route.PlaylistPage)?.id == list.id
    if (!list.readonly && here && list.songCount > 1) Choice(R.drawable.ic_grip, "Edit songs", "Move or remove them") { actions.nav.open(Route.PlaylistEdit(list.id, list.name)) }
    if (!list.readonly && !here) Choice(R.drawable.ic_add_01, "Add songs") { close(); actions.findSongs() }
    if (covers && !list.readonly) {
        Choice(R.drawable.ic_paint_board, "Change cover") { close(); pickCover() }
        Choice(R.drawable.ic_refresh, "Use automatic cover") {
            close()
            actions.attempt {
                graph.library.setCover(list.id, null)
                actions.say("Using the automatic cover")
            }
        }
    }
    if (!list.readonly) {
        Choice(R.drawable.ic_list_view, "Rename") { actions.nav.sheet = Sheet.NameList(list) }
        Choice(R.drawable.ic_delete_02, "Delete playlist") { actions.nav.sheet = Sheet.DeleteList(list) }
    }
}

@Composable
private fun OrderMenu(graph: Graph, actions: Actions, close: () -> Unit) = Menu {
    val order by graph.library.playlistOrder.collectAsState()
    Text("Sort playlists", Modifier.padding(horizontal = 20.dp).padding(bottom = 8.dp), style = Type.heading)
    val options = listOf(
        Triple(PlaylistSort.Name, "Name", null), Triple(PlaylistSort.Recent, "Recently updated", null),
        Triple(PlaylistSort.Custom, "My order", "Drag them to where you want"),
    )
    options.forEach { (sort, label, note) ->
        ItemRow(label, note, Modifier.semantics { selected = sort == order.sort }, onClick = {
            close()
            if (sort != PlaylistSort.Custom) return@ItemRow graph.library.setOrder(order.copy(sort = sort))
            // The first time, starts from what is on screen.
            val now = graph.library.playlists.value.data.orEmpty().map { it.id }
            graph.library.setOrder(order.copy(sort = sort, custom = order.custom.ifEmpty { now }))
            actions.nav.arranging = true
        }) { if (sort == order.sort) Glyph(R.drawable.ic_tick_02, Modifier.padding(end = 12.dp), tint = palette.accent) }
    }
}

@Composable
private fun AddTo(graph: Graph, actions: Actions, songs: List<Song>, close: () -> Unit) {
    val lists by graph.library.playlists.collectAsState()
    Text("Add to playlist", Modifier.padding(horizontal = 20.dp).padding(bottom = 8.dp), style = Type.heading)
    LazyColumn(Modifier.padding(bottom = 12.dp)) {
        item { Choice(R.drawable.ic_add_01, "New playlist") { actions.nav.sheet = Sheet.NameList(songs = songs) } }
        items(lists.data.orEmpty().filterNot { it.readonly }, { it.id }) { list ->
            PlaylistRow(list, null, menu = false) {
                close()
                actions.addTo(list, songs)
            }
        }
    }
}

@Composable
private fun NameDialog(start: String, title: String, close: () -> Unit, done: (String) -> Unit) {
    var name by remember { mutableStateOf(TextFieldValue(start, TextRange(0, start.length))) }
    val focus = remember { FocusRequester() }
    val finish = { if (name.text.isNotBlank()) done(name.text.trim()) }
    LaunchedEffect(Unit) { focus.requestFocus() }
    AlertDialog(
        close, containerColor = palette.surface, title = { Text(title, style = Type.heading) },
        text = {
            BasicTextField(
                name, { name = it },
                Modifier.fillMaxWidth().border(1.dp, palette.muted, RoundedCornerShape(12.dp)).padding(14.dp).focusRequester(focus),
                singleLine = true, textStyle = Type.body.copy(color = palette.text), cursorBrush = SolidColor(palette.accent),
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.Sentences, imeAction = ImeAction.Done),
                keyboardActions = KeyboardActions(onDone = { finish() }),
            )
        },
        dismissButton = { TextButton(close) { Text("Cancel", color = palette.text) } },
        confirmButton = { TextButton(finish, enabled = name.text.isNotBlank()) { Text("Save", color = palette.accent) } },
    )
}

/** Phone photos are far bigger than a cover needs and may exceed what the server accepts. */
private suspend fun readImage(context: Context, uri: Uri): ByteArray = withContext(Dispatchers.IO) {
    val bitmap = try {
        ImageDecoder.decodeBitmap(ImageDecoder.createSource(context.contentResolver, uri)) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            val largest = maxOf(info.size.width, info.size.height)
            if (largest > 1400) decoder.setTargetSize((info.size.width * 1400L / largest).toInt().coerceAtLeast(1), (info.size.height * 1400L / largest).toInt().coerceAtLeast(1))
        }
    } catch (error: ImageDecoder.DecodeException) {
        throw IOException("That picture can't be read", error)
    }
    ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.JPEG, 90, it) }.toByteArray()
}
