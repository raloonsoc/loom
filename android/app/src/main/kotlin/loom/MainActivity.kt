package loom

import android.Manifest
import android.app.SearchManager
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.provider.MediaStore
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.lifecycle.ViewModel
import java.io.IOException
import kotlinx.coroutines.launch
import loom.data.RecapJob
import loom.data.ThemeMode
import loom.playback.CarMenu
import loom.ui.Actions
import loom.ui.LoomTheme
import loom.ui.Nav
import loom.ui.PlayerPage
import loom.ui.Root
import loom.ui.Tab

class MainActivity : ComponentActivity() {
    /** Survives rotation, unlike the activity. */
    class Held : ViewModel() {
        val nav = Nav()
        var actions: Actions? = null
    }

    private val held: Held by viewModels()
    private val askNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val actions = held.actions ?: Actions(graph, held.nav).also { held.actions = it }
        graph.accounts.current.value?.let(graph.library::switchTo)
        if (savedInstanceState == null) handle(intent)
        setContent {
            val mode by graph.settings.theme.flow.collectAsState()
            val dark = if (mode == ThemeMode.System) isSystemInDarkTheme() else mode == ThemeMode.Dark
            LaunchedEffect(dark) {
                val style = if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(style, style)
            }
            val queue = graph.playback.queue.collectAsState()
            val cover by remember { derivedStateOf { queue.value.current?.song?.coverArt } }
            LoomTheme(mode, cover) { Root(graph, actions, ::askForNotifications) }
        }
    }

    override fun onStart() {
        super.onStart()
        if (graph.accounts.current.value == null) return
        graph.scope.launch { graph.library.refresh() }
        graph.scope.launch { graph.playback.checkRemote() }
        graph.scope.launch { graph.downloads.catchUp() }
        graph.scope.launch {
            graph.plays.send()
            graph.plays.copy()
        }
        graph.scope.launch { graph.forYou.open() }
        graph.scope.launch { graph.home.open() }
        graph.scope.launch { graph.recaps.plan() }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    private fun handle(intent: Intent) {
        when (intent.action) {
            "loom.SEARCH" -> {
                held.nav.player = null
                held.nav.select(Tab.Search)
                held.nav.searchFocus++
            }
            MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH -> {
                val query = intent.getStringExtra(SearchManager.QUERY).orEmpty()
                if (graph.accounts.current.value != null) graph.scope.launch {
                    val choice = try {
                        CarMenu(graph) { }.spoken(query)
                    } catch (_: IOException) {
                        null
                    }
                    if (choice == null || choice.songs.isEmpty()) return@launch
                    if (choice.shuffle) graph.playback.shuffleSongs(choice.songs, choice.source) else graph.playback.playSongs(choice.songs, choice.start, choice.source)
                    held.nav.player = PlayerPage.Cover
                }
            }
            RecapJob.OPEN -> if (graph.accounts.current.value != null) {
                held.nav.reset()
                held.nav.select(Tab.Home)
                held.nav.recap = true
            }
            "loom.RESUME" -> {
                graph.playback.restoreNow()
                graph.playback.play()
                held.nav.player = PlayerPage.Cover
            }
        }
    }

    /** Asked the first time something plays, when the controls outside the app start to matter. */
    private fun askForNotifications() {
        if (android.os.Build.VERSION.SDK_INT >= 33) askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
}
