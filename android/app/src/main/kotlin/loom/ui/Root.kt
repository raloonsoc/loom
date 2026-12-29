package loom.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterExitState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import loom.Graph

@Composable
fun Root(graph: Graph, actions: Actions, askForNotifications: () -> Unit) {
    val account by graph.accounts.current.collectAsState()
    val nav = actions.nav
    val current = account
    CompositionLocalProvider(LocalActions provides actions) {
        Box(Modifier.fillMaxSize().background(palette.page)) {
            if (current == null) return@Box Login(graph, first = true) { }
            LaunchedEffect(current.key) {
                graph.library.switchTo(current)
                graph.playback.switchTo(current)
                graph.downloads.load()
                graph.playback.checkRemote()
                graph.plays.copy()
            }
            LaunchedEffect(Unit) {
                graph.playback.playing.first { it }
                askForNotifications()
            }
            LaunchedEffect(Unit) {
                graph.playback.problem.collect {
                    if (it != null) actions.say(it)
                    graph.playback.dismissProblem()
                }
            }
            BackHandler(nav.canGoBack) { nav.back() }
            // Once the player covers everything, what is behind neither moves nor is drawn.
            val drag = remember { mutableFloatStateOf(0f) }
            var opened by remember { mutableStateOf(false) }
            CompositionLocalProvider(LocalInView provides (nav.player == null && !nav.recap)) {
                Column(Modifier.fillMaxSize().drawWithContent { if (!opened || drag.floatValue > 0f) drawContent() }) {
                    val holder = rememberSaveableStateHolder()
                    Box(Modifier.weight(1f).fillMaxWidth().statusBarsPadding()) {
                        key(current.key) {
                            val route = nav.route
                            holder.SaveableStateProvider("${current.key}/${nav.tab}/${nav.stack.size}/${route.key}") { Screen(graph, route) }
                        }
                        Messages(actions, Modifier.align(Alignment.BottomCenter))
                    }
                    val typing = WindowInsets.ime.getBottom(LocalDensity.current) > 0
                    if (!typing) Column(Modifier.navigationBarsPadding()) {
                        MiniPlayer(graph) { nav.player = PlayerPage.Cover }
                        Tabs(nav)
                    }
                }
            }
            AnimatedVisibility(
                nav.player != null,
                enter = slideInVertically(tween(320)) { it } + fadeIn(tween(120)),
                exit = slideOutVertically(tween(260)) { it } + fadeOut(tween(260, 120)),
            ) {
                // Keeps the last page while the player slides away.
                var page by remember { mutableStateOf(nav.player ?: PlayerPage.Cover) }
                nav.player?.let { page = it }
                val still = transition.currentState == EnterExitState.Visible && transition.targetState == EnterExitState.Visible
                DisposableEffect(still) {
                    opened = still
                    onDispose { opened = false }
                }
                DisposableEffect(Unit) { onDispose { drag.floatValue = 0f } }
                Box(Modifier.fillMaxSize()) {
                    PlayerScreen(graph, page, drag, { nav.player = it }, { nav.player = null })
                    // At the top, so it never covers the controls.
                    Messages(actions, Modifier.align(Alignment.TopCenter).statusBarsPadding().padding(top = 52.dp))
                }
            }
            RecapLayer(graph)
            Sheets(graph, actions)
        }
    }
}

@Composable
private fun Screen(graph: Graph, route: Route) = when (route) {
    Route.Home -> HomeScreen(graph)
    Route.Library -> LibraryScreen(graph)
    Route.Playlists -> PlaylistsScreen(graph)
    is Route.Albums -> AlbumsScreen(graph, route.source)
    Route.Artists -> ArtistsScreen(graph)
    Route.Genres -> GenresScreen(graph)
    Route.Years -> YearsScreen(graph)
    is Route.Folder -> FolderScreen(graph, route.id, route.name)
    Route.Radio -> RadioScreen(graph)
    Route.Podcasts -> PodcastsScreen(graph)
    is Route.ShowPage -> ShowScreen(graph, route.show)
    Route.Favorites -> FavoritesScreen(graph)
    is Route.MixPage -> MixScreen(graph, route.id)
    Route.NotInterested -> NotInterestedScreen(graph)
    Route.Search -> SearchScreen(graph)
    is Route.PlaylistPage -> PlaylistScreen(graph, route.id, route.name)
    is Route.AlbumPage -> AlbumScreen(graph, route.id)
    is Route.ArtistPage -> ArtistScreen(graph, route.id)
    Route.Settings -> SettingsScreen(graph)
    Route.Downloads -> DownloadsScreen(graph)
    Route.Statistics -> StatisticsScreen(graph)
    Route.AddAccount -> {
        val nav = LocalActions.current.nav
        Login(graph, first = false) { nav.reset() }
    }
}

@Composable
private fun Tabs(nav: Nav) = Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp)) {
    Tab.entries.forEach { tab ->
        val on = nav.tab == tab
        val color = if (on) palette.text else palette.muted
        Column(
            Modifier.weight(1f).clip(RoundedCornerShape(14.dp)).clickable(role = Role.Tab) { nav.select(tab) }
                .semantics { selected = on }.heightIn(min = 52.dp).padding(vertical = 6.dp),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
        ) {
            Glyph(tab.icon, tint = color)
            Text(tab.label, style = Type.label, color = color)
        }
    }
}

@Composable
fun Messages(actions: Actions, modifier: Modifier) {
    val message = actions.message
    var last by remember { mutableStateOf(message) }
    if (message != null) last = message
    LaunchedEffect(message) {
        if (message == null) return@LaunchedEffect
        delay(if (message.action != null) 6000 else 3500)
        if (actions.message === message) actions.message = null
    }
    AnimatedVisibility(message != null, modifier, enter = fadeIn() + slideInVertically { it / 2 }, exit = fadeOut()) {
        val shown = last ?: return@AnimatedVisibility
        val p = palette
        val shape = RoundedCornerShape(14.dp)
        Row(
            Modifier.padding(10.dp).widthIn(max = 480.dp).fillMaxWidth().shadow(12.dp, shape).background(p.raised, shape).border(1.dp, p.border, shape)
                .heightIn(min = 50.dp).padding(start = 16.dp, end = 6.dp).semantics { liveRegion = LiveRegionMode.Polite },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(shown.text, Modifier.weight(1f).padding(vertical = 8.dp), style = Type.item, color = p.text, maxLines = 2)
            if (shown.action != null) Text(
                shown.action,
                Modifier.clip(RoundedCornerShape(10.dp)).clickable(role = Role.Button) {
                    actions.message = null
                    shown.run()
                }.padding(horizontal = 12.dp, vertical = 14.dp),
                style = Type.button, color = p.accent,
            )
        }
    }
}
