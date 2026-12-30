package loom.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.inLibrary
import loom.data.Account
import loom.data.Ranked
import loom.data.Settings
import loom.data.Stats
import loom.data.ThemeMode

@Composable
private fun Page(title: String, content: @Composable ColumnScope.() -> Unit) = Column(Modifier.fillMaxSize()) {
    TopBar(LocalActions.current.nav::back)
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(pagePadding())) {
        Text(title, Modifier.padding(start = 20.dp, bottom = 8.dp), style = Type.title)
        content()
    }
}

@Composable
private fun Setting(title: String, note: String? = null, onClick: (() -> Unit)? = null, modifier: Modifier = Modifier, trailing: @Composable () -> Unit = {}) = Row(
    modifier.fillMaxWidth().then(if (onClick != null) Modifier.clickable(onClick = onClick) else Modifier).heightIn(min = 56.dp).padding(horizontal = 20.dp, vertical = 8.dp),
    horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
) {
    Column(Modifier.weight(1f)) {
        Text(title, style = Type.item)
        if (note != null) Text(note, style = Type.small, color = palette.muted)
    }
    trailing()
}

@Composable
private fun Toggle(entry: Settings.Entry<Boolean>, title: String, note: String? = null, enabled: Boolean = true, onChange: (Boolean) -> Unit = {}) {
    val on by entry.flow.collectAsState()
    val change = { new: Boolean ->
        entry.value = new
        onChange(new)
    }
    Setting(title, note, { if (enabled) change(!on) }, if (enabled) Modifier else Modifier.alpha(0.45f)) {
        Switch(
            on && enabled, change, enabled = enabled, colors = SwitchDefaults.colors(
                checkedTrackColor = palette.accent, checkedThumbColor = Color.White, uncheckedThumbColor = Color.White,
                uncheckedTrackColor = palette.muted.copy(alpha = 0.45f), uncheckedBorderColor = Color.Transparent,
            ),
        )
    }
}

@Composable
private fun <T> Pick(entry: Settings.Entry<T>, title: String, note: String?, options: List<Pair<T, String>>) {
    val value by entry.flow.collectAsState()
    var open by remember { mutableStateOf(false) }
    Setting(title, note, { open = true }) {
        Box {
            Text(options.find { it.first == value }?.second ?: "$value", style = Type.item, color = palette.accent)
            DropdownMenu(open, { open = false }, containerColor = palette.raised) {
                options.forEach { (option, label) ->
                    DropdownMenuItem({ Text(label, style = Type.item, color = if (option == value) palette.accent else palette.text) }, {
                        entry.value = option
                        open = false
                    })
                }
            }
        }
    }
}

private val QUALITY = listOf(0 to "Original", 320 to "320 kbps", 256 to "256 kbps", 192 to "192 kbps", 128 to "128 kbps", 96 to "96 kbps")

@Composable
fun SettingsScreen(graph: Graph) = Page("Settings") {
    val actions = LocalActions.current
    val nav = actions.nav
    val settings = graph.settings
    val accounts by graph.accounts.all.collectAsState()
    val current by graph.accounts.current.collectAsState()
    var leaving by remember { mutableStateOf<Account?>(null) }

    Setting("Downloads", "Storage, mobile data and updates", { nav.open(Route.Downloads) }) { Glyph(R.drawable.ic_download, size = 20.dp, tint = palette.muted) }
    Setting("Statistics", "What you listen to in Loom", { nav.open(Route.Statistics) }) { Glyph(R.drawable.ic_clock_01, size = 20.dp, tint = palette.muted) }

    Setting("Not interested", "Songs that For you leaves out", { nav.open(Route.NotInterested) }) { Glyph(R.drawable.ic_not_interested, size = 20.dp, tint = palette.muted) }

    Section("Playback")
    Pick(settings.crossfadeSeconds, "Crossfade", "Overlaps the end of a song with the next one", listOf(0 to "Off") + (1..12).map { it to "$it s" })
    val canMix by graph.library.canMix.collectAsState()
    val autoMix by settings.autoMix.flow.collectAsState()
    val mixes = canMix && autoMix
    if (canMix) Toggle(settings.autoMix, "AutoMix", "Mixes songs like a DJ when they fit, and overlaps the rest. Shuffle isn't fully random: songs that mix well come sooner")
    Toggle(settings.balancedShuffle, "Balanced shuffle", if (mixes) "Off while AutoMix picks the order" else "Spreads artists out and leaves recent songs for later", enabled = !mixes)
    Toggle(settings.levelVolume, "Level volume", "Works if your server sends each song's loudness")

    Section("When the connection drops")
    Pick(settings.retrySeconds, "Keep trying for", null, listOf(5, 10, 15, 30, 60).map { it to "$it s" })
    Toggle(settings.skipWhenOffline, "Then skip to the next song", "Only if it's already on this phone")

    Section("Streaming quality")
    Pick(settings.wifiBitRate, "On Wi-Fi", null, QUALITY)
    Pick(settings.mobileBitRate, "On mobile data", "Lower quality needs a server that converts audio", QUALITY)

    Section("Appearance")
    val theme by settings.theme.flow.collectAsState()
    Segments(ThemeMode.entries.map { it.name }, theme.ordinal, Modifier.padding(horizontal = 20.dp, vertical = 4.dp)) { settings.theme.value = ThemeMode.entries[it] }

    Section("Servers")
    accounts.forEach { account ->
        val on = account.key == current?.key
        Setting(account.user, account.host, {
            if (!on) {
                graph.accounts.select(account)
                nav.reset()
            }
        }) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (on) Glyph(R.drawable.ic_tick_02, tint = palette.accent, label = "In use")
                IconAction(R.drawable.ic_delete_02, "Sign out of ${account.host}", size = 20.dp, tint = palette.muted) { leaving = account }
            }
        }
    }
    Setting("Add a server", onClick = { nav.open(Route.AddAccount) }) { Glyph(R.drawable.ic_add_01, size = 20.dp, tint = palette.muted) }

    leaving?.let { account ->
        AlertDialog(
            { leaving = null }, containerColor = palette.surface, title = { Text("Sign out?", style = Type.heading) },
            text = { Text("Downloads and statistics for ${account.user} on ${account.host} will be deleted from this phone.", style = Type.body, color = palette.muted) },
            dismissButton = { TextButton({ leaving = null }) { Text("Cancel", color = palette.text) } },
            confirmButton = {
                TextButton({
                    leaving = null
                    nav.reset()
                    graph.playback.leave(account)
                    graph.accounts.remove(account)
                    graph.scope.launch {
                        graph.downloads.forget(account)
                        graph.files.forget(account.key)
                    }
                }) { Text("Sign out", color = palette.danger) }
            },
        )
    }
}

@Composable
fun NotInterestedScreen(graph: Graph) = Page("Not interested") {
    val songs by graph.forYou.hidden.collectAsState()
    LaunchedEffect(Unit) { graph.forYou.open() }
    if (songs.isEmpty()) Notice("Songs you mark as “Not interested” appear here.")
    songs.forEach { song ->
        ItemRow(song.title, song.subtitle, cover = { Cover(song.coverArt, 44.dp) }) {
            IconAction(R.drawable.ic_refresh, "Suggest ${song.title} again", size = 20.dp, tint = palette.muted) { graph.forYou.hide(song, false) }
        }
    }
}

@Composable
fun DownloadedLists(graph: Graph) = Column {
    val actions = LocalActions.current
    val state by graph.downloads.current.collectAsState()
    val lists by graph.library.playlists.collectAsState()
    val mine = lists.data.orEmpty().filter { it.id in state.lists }
    if (mine.isEmpty()) Text(
        "Open a playlist and tap the download button to keep it on this phone.",
        Modifier.padding(horizontal = 20.dp, vertical = 6.dp), style = Type.body, color = palette.muted,
    )
    mine.forEach { list ->
        val progress = state.lists.getValue(list.id)
        ItemRow(
            list.name, if (progress.complete) bytes(progress.bytes) else "${"%,d".format(progress.done)} of ${"%,d".format(progress.total)}",
            onClick = { actions.nav.open(Route.PlaylistPage(list.id, list.name)) }, downloaded = progress.complete,
            cover = { Cover(list.coverArt, 44.dp, icon = R.drawable.ic_playlist_01) },
        ) { IconAction(R.drawable.ic_more_horizontal, "Options for ${list.name}", size = 20.dp, tint = palette.muted) { actions.nav.sheet = Sheet.OfPlaylist(list) } }
    }
}

@Composable
fun DownloadsScreen(graph: Graph) = Page("Downloads") {
    val actions = LocalActions.current
    val state by graph.downloads.current.collectAsState()
    var cache by remember { mutableLongStateOf(0) }
    LaunchedEffect(Unit) { cache = graph.audio.cacheBytes() }

    Column(Modifier.padding(horizontal = 20.dp, vertical = 4.dp)) {
        val free = graph.app.filesDir.usableSpace
        val total = (state.bytes + cache + free).coerceAtLeast(1).toFloat()
        Row(Modifier.fillMaxWidth().height(10.dp).clip(CircleShape).background(palette.track)) {
            if (state.bytes > 0) Box(Modifier.fillMaxHeight().weight(state.bytes / total).background(palette.accent))
            if (cache > 0) Box(Modifier.fillMaxHeight().weight(cache / total).background(palette.muted))
            Box(Modifier.weight((free / total).coerceAtLeast(0.001f)))
        }
        Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Key(palette.accent, "Downloads ${bytes(state.bytes)}")
            Key(palette.muted, "Cache ${bytes(cache)}")
            Key(palette.track, "Free ${bytes(free)}")
        }
    }

    Section("Downloaded playlists")
    DownloadedLists(graph)

    Section("Preferences")
    Toggle(graph.settings.downloadOnMobile, "Use mobile data", "When off, downloads wait for Wi-Fi") {
        if (state.lists.values.any { !it.complete }) graph.downloads.start(asked = false)
    }
    Toggle(graph.settings.keepUpdated, "Keep playlists up to date", "New songs download on their own") {
        graph.scope.launch { graph.downloads.catchUp() }
    }
    Toggle(graph.settings.preload, "Load the next songs early", "Keeps playing through short drops in signal")
    Pick(graph.settings.cacheMb, "Cache limit", "For songs you play without downloading. Applies next time Loom starts", listOf(256 to "256 MB", 512 to "512 MB", 1024 to "1 GB", 2048 to "2 GB", 5120 to "5 GB"))
    Setting("Clear cache", "Downloads are kept", {
        actions.attempt {
            graph.audio.clearCache()
            cache = graph.audio.cacheBytes()
            actions.say("Cache cleared")
        }
    })
}

@Composable
private fun Key(color: Color, text: String) = Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
    Box(Modifier.size(8.dp).background(color, CircleShape))
    Text(text, style = Type.small, color = palette.muted)
}

@Composable
fun StatisticsScreen(graph: Graph) = Page("Statistics") {
    val nav = LocalActions.current.nav
    var period by rememberSaveable { mutableIntStateOf(0) }
    val changes by graph.plays.changes.collectAsState()
    var stats by remember { mutableStateOf<Stats?>(null) }
    LaunchedEffect(period, changes) {
        val today = LocalDate.now()
        val from = when (period) {
            0 -> today.minusDays(6)
            1 -> today.minusDays(29)
            else -> today.withDayOfYear(1)
        }
        stats = graph.accounts.current.value?.let { graph.plays.stats(it, from.atStartOfDay(ZoneId.systemDefault()).toInstant().toEpochMilli()) }
    }
    Segments(listOf("7 days", "30 days", "This year"), period, Modifier.padding(horizontal = 20.dp)) { period = it }
    val shown = stats ?: return@Page
    if (shown.ms == 0L) return@Page Notice("Nothing yet. What you play in Loom will be counted here.")
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 16.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Figure(clockLong((shown.ms / 1000).toInt()), "listened", Modifier.weight(1f))
        Figure("%,d".format(shown.plays), if (shown.plays == 1) "song played" else "songs played", Modifier.weight(1f))
    }
    Ranking("Top songs", shown.songs, R.drawable.ic_music_note_01, null)
    Ranking("Top artists", shown.artists, R.drawable.ic_user_02) { nav.open(Route.ArtistPage(it.id)) }
    Ranking("Top albums", shown.albums, R.drawable.ic_disc_3) { nav.open(Route.AlbumPage(it.id)) }
}

@Composable
private fun Figure(value: String, label: String, modifier: Modifier) =
    Column(modifier.background(palette.surface, RoundedCornerShape(16.dp)).padding(16.dp)) {
        Text(value, style = Type.heading)
        Text(label, style = Type.small, color = palette.muted)
    }

@Composable
private fun Ranking(title: String, rows: List<Ranked>, icon: Int, onClick: ((Ranked) -> Unit)?) {
    if (rows.isEmpty()) return
    Section(title)
    rows.forEachIndexed { i, row ->
        ItemRow(
            row.title, row.subtitle, onClick = if (onClick != null && inLibrary(row.id)) ({ onClick(row) }) else null,
            cover = {
                Text("${i + 1}", Modifier.size(width = 22.dp, height = 20.dp), style = Type.digits, color = palette.muted)
                Cover(row.cover, 40.dp, icon = icon)
            },
        ) { Text(count(row.plays, "play"), Modifier.padding(end = 10.dp), style = Type.digits, color = palette.muted) }
    }
}
