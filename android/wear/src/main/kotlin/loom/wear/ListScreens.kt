package loom.wear

import android.text.format.DateFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PageSize
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.unit.dp
import androidx.wear.compose.foundation.SwipeToDismissBoxState
import androidx.wear.compose.foundation.edgeSwipeToDismiss
import androidx.wear.compose.foundation.lazy.TransformingLazyColumn
import androidx.wear.compose.foundation.lazy.TransformingLazyColumnItemScope
import androidx.wear.compose.foundation.lazy.TransformingLazyColumnScope
import androidx.wear.compose.foundation.lazy.TransformingLazyColumnState
import androidx.wear.compose.foundation.lazy.itemsIndexed
import androidx.wear.compose.foundation.rotary.RotaryScrollableDefaults
import androidx.wear.compose.foundation.rotary.rotaryScrollable
import java.io.IOException
import java.util.Date
import kotlin.math.absoluteValue
import kotlin.math.sqrt
import kotlinx.coroutines.launch
import loom.Act
import loom.Shelf
import loom.SongPage

/** A list that follows the round screen: rows shrink a little towards the top and the bottom. */
@Composable
private fun RoundList(
    active: Boolean, state: TransformingLazyColumnState, top: Float = 18f, content: TransformingLazyColumnScope.() -> Unit,
) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(active) { if (active) focus.requestFocus() }
    TransformingLazyColumn(
        Modifier.fillMaxSize().rotaryScrollable(RotaryScrollableDefaults.behavior(state), focus), state,
        PaddingValues(start = 18.dp, end = 18.dp, top = top.dp, bottom = 56.dp),
        verticalArrangement = Arrangement.spacedBy(5.dp), horizontalAlignment = Alignment.CenterHorizontally,
        rotaryScrollableBehavior = null, content = content,
    )
}

/** As wide as the screen is at that height. Runs only when drawing. */
private fun TransformingLazyColumnItemScope.rounded() = Modifier.graphicsLayer {
    val top = scrollProgress.topOffsetFraction
    val bottom = scrollProgress.bottomOffsetFraction
    // The corners of a row are empty, so its last bit does not count.
    val far = (if (top + bottom > 1f) bottom - 0.5f else 0.5f - top) - (bottom - top) * 0.15f
    val half = sqrt((0.25f - far * far).coerceAtLeast(0.06f))
    scaleX = (half / HALF).coerceIn(0.66f, 1f)
    scaleY = scaleX
    // Towards the middle, so the rows stay together.
    transformOrigin = TransformOrigin(0.5f, if (top + bottom > 1f) 0f else 1f)
    alpha = (1f - (far - 0.36f) * 3.5f).coerceIn(0.35f, 1f)
}

/** Half of what a row takes up, with the screen's width as 1. */
private const val HALF = 0.405f

private fun TransformingLazyColumnScope.heading(text: String, note: String? = null) = item(key = "heading") {
    Column(Modifier.fillMaxWidth().padding(bottom = 5.dp).then(rounded()), horizontalAlignment = Alignment.CenterHorizontally) {
        Text(text, Type.title, Modifier.padding(horizontal = 30.dp))
        if (note != null) Text(note, Type.note)
    }
}

@Composable
fun HomeScreen(graph: Graph, nav: Nav, entry: Entry, active: Boolean) {
    val stage = graph.stage
    val seen by stage.seen.collectAsState()
    val place by stage.place.collectAsState()
    val linked by stage.linked.collectAsState()
    val home by graph.lists.home.collectAsState()
    val account by graph.accounts.current.collectAsState()
    val context = LocalContext.current
    val now = seen?.now
    if (now?.signedIn == false && place == Place.Phone) return Message("Open Loom on your phone to sign in")
    if (linked == false && home == null && account == null) return Message("Bring your phone closer. Loom has to be on it too.")
    val time = remember(seen) { DateFormat.getTimeFormat(context).format(Date()) }
    val state = entry.list
    LaunchedEffect(state) { snapshotFlow { state.isScrollInProgress }.collect { if (it) entry.touched = true } }
    // The list fills up as answers arrive, and would hold on to whatever came first.
    LaunchedEffect(home == null, now?.song == null, place) { if (!entry.touched) state.scrollToItem(0) }
    RoundList(active, state) {
        fun ready() = item(key = "ready") {
            Chip("Ready to play", "No connection needed", { nav.open(Route.Ready) }, rounded()) { ChipIcon(R.drawable.ic_download, Color(0xFF3A3A41)) }
        }
        heading(time)
        now?.song?.let { song ->
            item(key = "now") {
                Chip(
                    song.title, song.subtitle, { nav.open(Route.Player) }, rounded(), GreenCard,
                    end = {
                        Box(Modifier.size(38.dp).clip(CircleShape).clickable { stage.order(if (now.playing) Act.Pause else Act.Play) }, Alignment.Center) {
                            Glyph(if (now.playing) R.drawable.ic_pause else R.drawable.ic_play, 19.dp)
                        }
                    },
                ) { Cover(song.coverArt, Art.ROW, Modifier.size(34.dp), CircleShape) }
            }
        }
        // With nothing else at hand, what is already here comes first.
        if (place == Place.Watch && linked == false) ready()
        val some = home
        if (some != null && some.mixes.isNotEmpty()) item(key = "foryou") {
            Chip("For you", null, { nav.open(Route.ForYou) }, rounded()) { ChipIcon(R.drawable.ic_disc_3, Color(0xFF6D28D9)) }
        }
        if (some != null) item(key = "playlists") {
            Chip("Playlists", null, { nav.open(Route.Playlists) }, rounded()) { ChipIcon(R.drawable.ic_playlist_01, Color(0xFF3A3A41)) }
        }
        some?.favourites?.let { shelf ->
            item(key = "favourites") { Chip(shelf.name, null, { nav.open(Route.Songs(shelf)) }, rounded()) { ChipIcon(R.drawable.ic_favourite_filled, Green) } }
        }
        if (place == Place.Watch && linked != false) ready()
        item(key = "output") {
            Chip("Play on", if (place == Place.Phone) "Phone" else "Watch", { nav.open(Route.Output) }, rounded()) {
                ChipIcon(if (place == Place.Phone) R.drawable.ic_phone else R.drawable.ic_watch, Color(0xFF3A3A41))
            }
        }
    }
}

@Composable
fun ForYouScreen(graph: Graph, nav: Nav, entry: Entry, active: Boolean) {
    val home by graph.lists.home.collectAsState()
    val pairs = remember(home) { home?.mixes.orEmpty().chunked(2) }
    RoundList(active, entry.list) {
        heading("For you")
        itemsIndexed(pairs, key = { _, pair -> pair.first().id }) { _, pair ->
            Row(Modifier.fillMaxWidth().then(rounded()), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally)) {
                for (mix in pair) Column(
                    Modifier.width(80.dp).clip(RoundedCornerShape(16.dp)).clickable { nav.open(Route.Songs(mix)) }, horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Cover(mix.cover, Art.CARD, Modifier.size(80.dp), RoundedCornerShape(16.dp))
                    Text(mix.name, type(11f, true), Modifier.padding(top = 3.dp, bottom = 4.dp))
                }
            }
        }
    }
}

@Composable
fun PlaylistsScreen(graph: Graph, nav: Nav, entry: Entry, swipe: SwipeToDismissBoxState, active: Boolean) {
    val home by graph.lists.home.collectAsState()
    val lists = home?.playlists.orEmpty()
    if (lists.isEmpty()) return Message(if (home == null) "" else "No playlists yet")
    val pager = rememberPagerState(entry.pager.intValue) { lists.size }
    LaunchedEffect(pager) { snapshotFlow { pager.settledPage }.collect { entry.pager.intValue = it } }
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    var turned by remember { mutableFloatStateOf(0f) }
    val shown = lists[pager.currentPage.coerceIn(lists.indices)]
    Box(Modifier.fillMaxSize()) {
        // The tiny cover, stretched, is as soft as a blurred one and costs nothing.
        Cover(shown.cover, Art.ROW, Modifier.fillMaxSize().drawWithContent { drawContent(); drawRect(Color(0xB3000000)) }, RectangleShape, Color.Black)
        HorizontalPager(
            pager, Modifier.fillMaxSize().edgeSwipeToDismiss(swipe).turns(active) {
                turned += it
                val by = turned.toInt()
                if (by != 0) {
                    turned -= by
                    val to = (pager.targetPage + by).coerceIn(lists.indices)
                    if (to != pager.targetPage) {
                        haptics.performHapticFeedback(HapticFeedbackType.SegmentFrequentTick)
                        scope.launch { pager.animateScrollToPage(to) }
                    }
                }
            },
            contentPadding = PaddingValues(horizontal = 55.dp), pageSize = PageSize.Fixed(114.dp), pageSpacing = 4.dp, beyondViewportPageCount = 1, verticalAlignment = Alignment.Top,
            key = { lists[it].id },
        ) { page ->
            val list = lists[page]
            Cover(
                list.cover, Art.CARD,
                Modifier.offset(y = 34.dp).size(114.dp).graphicsLayer {
                    val far = ((pager.currentPage - page) + pager.currentPageOffsetFraction).absoluteValue.coerceIn(0f, 1f)
                    scaleX = 1f - 0.26f * far
                    scaleY = scaleX
                    alpha = 1f - 0.45f * far
                }.clickable { nav.open(Route.Songs(list)) },
                RoundedCornerShape(24.dp),
            )
        }
        Column(Modifier.align(Alignment.TopCenter).offset(y = 153.dp).padding(horizontal = 36.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(shown.name, type(18f, true))
            Text(songs(shown.count), type(12f, color = Soft))
        }
    }
}

private fun songs(count: Int) = if (count == 1) "1 song" else "%,d songs".format(java.util.Locale.US, count)

private fun length(page: SongPage): String {
    val minutes = page.songs.sumOf { it.duration } / 60
    return songs(page.total) + if (page.songs.size < page.total) "" else if (minutes >= 60) ", ${minutes / 60} h ${minutes % 60} min" else ", $minutes min"
}

@Composable
fun SongsScreen(graph: Graph, nav: Nav, entry: Entry, shelf: Shelf, swipe: SwipeToDismissBoxState, active: Boolean) {
    val stage = graph.stage
    var failed by remember { mutableStateOf(false) }
    val page by entry.page
    LaunchedEffect(entry) {
        if (page?.let { it.songs.size >= it.total } == true) return@LaunchedEffect
        try {
            graph.lists.page(shelf.id).collect { entry.page.value = it }
        } catch (_: IOException) {
            failed = page == null
        }
    }
    val seen by stage.seen.collectAsState()
    val now = seen?.now?.song?.id
    if (failed) return Message("Can't load it without a connection")
    val state = entry.list
    Box(Modifier.fillMaxSize()) {
        Cover(
            shelf.cover, Art.CARD,
            Modifier.fillMaxSize().graphicsLayer { alpha = if (state.anchorItemIndex <= 1) 1f else 0.35f }.drawWithContent {
                drawContent()
                drawRect(Shade)
            },
            RectangleShape, Color.Black,
        )
        RoundList(active, state, top = 32f) {
            item(key = "top") {
                Column(Modifier.fillMaxWidth().then(rounded()), horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(shelf.name, type(24f, true), Modifier.padding(horizontal = 16.dp), center = true)
                    Text(page?.let(::length) ?: shelf.note.orEmpty(), type(12f, color = Soft))
                    Row(Modifier.padding(vertical = 8.dp), Arrangement.spacedBy(8.dp)) {
                        RoundAction(R.drawable.ic_play, "Play", 52.dp, 26.dp, back = White, tint = Night) {
                            page?.songs?.firstOrNull()?.let {
                                stage.order(Act.Open, page = shelf.id, song = it)
                                nav.openPlayer()
                            }
                        }
                        RoundAction(R.drawable.ic_shuffle, "Shuffle", 52.dp, 24.dp, back = Green) {
                            stage.order(Act.Mix, page = shelf.id)
                            nav.openPlayer()
                        }
                    }
                }
            }
            page?.let { list ->
                itemsIndexed(list.songs, key = { i, song -> "$i/${song.id}" }) { i, song ->
                    SwipeRow(
                        "Add to queue", false,
                        {
                            stage.order(Act.Enqueue, song = song)
                            stage.say("Added to queue")
                        },
                        rounded().edgeSwipeToDismiss(swipe),
                    ) {
                        SongRow(song.title, song.subtitle, song.coverArt, song.id == now, {
                            stage.order(Act.Open, page = shelf.id, index = i, song = song)
                            nav.openPlayer()
                        })
                    }
                }
            }
        }
    }
}

private val Shade = Brush.verticalGradient(listOf(Color(0x59000000), Color(0xC7000000), Color.Black))

@Composable
fun QueueScreen(graph: Graph, entry: Entry, swipe: SwipeToDismissBoxState, active: Boolean) {
    val stage = graph.stage
    val seen by stage.seen.collectAsState()
    val uid = seen?.now?.uid
    var failed by remember { mutableStateOf(false) }
    var queue by entry.queue
    LaunchedEffect(uid, seen?.now?.shuffled) {
        try {
            queue = stage.queue()
        } catch (_: IOException) {
            failed = queue == null
        }
    }
    val all = queue ?: return Message(if (failed) "Can't reach your phone" else "")
    val items = all.items.drop(all.cursor)
    if (items.isEmpty()) return Message("The queue is empty")
    RoundList(active, entry.list) {
        heading("Queue")
        itemsIndexed(items, key = { _, item -> item.uid }) { i, item ->
            val row = @Composable {
                SongRow(item.song.title, item.song.subtitle, item.song.coverArt, i == 0, { if (i > 0) stage.order(Act.Jump, item.uid) })
            }
            if (i == 0) Box(Modifier.animateItem().then(rounded())) { row() }
            else SwipeRow(
                "Remove from queue", true,
                {
                    stage.order(Act.Remove, item.uid)
                    queue = all.copy(items = all.items.filterNot { it.uid == item.uid })
                },
                Modifier.animateItem().then(rounded()).edgeSwipeToDismiss(swipe),
            ) { row() }
        }
    }
}

@Composable
fun ReadyScreen(graph: Graph, nav: Nav, entry: Entry, active: Boolean) {
    val lists by entry.ready
    val sync by ReadyJob.progress.collectAsState()
    LaunchedEffect(entry, sync.done, sync.active) { entry.ready.value = graph.lists.ready() }
    val linked by graph.stage.linked.collectAsState()
    val all = lists ?: return
    val syncNote = when {
        !sync.active -> null
        sync.total > 0 -> "Syncing ${sync.done} / ${sync.total} songs…"
        else -> "Syncing…"
    }
    if (all.isEmpty()) return Message(syncNote ?: "Your music gets ready by itself while the watch charges near your phone", null)
    RoundList(active, entry.list) {
        heading("Ready to play", syncNote ?: if (linked == false) "No phone" else null)
        itemsIndexed(all, key = { _, page -> page.id }) { _, page ->
            val cover = remember(page) { page.songs.firstNotNullOfOrNull { it.coverArt } }
            Chip(page.name, songs(page.songs.size), { nav.open(Route.Songs(Shelf(page.id, page.name, cover = cover, count = page.songs.size))) }, rounded()) {
                Cover(cover, Art.ROW, Modifier.size(34.dp), CircleShape)
            }
        }
    }
}
