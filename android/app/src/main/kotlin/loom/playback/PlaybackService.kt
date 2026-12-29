package loom.playback

import android.app.PendingIntent
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.annotation.OptIn
import androidx.media3.common.MediaItem
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.CommandButton
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaConstants
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionError
import androidx.media3.session.SessionResult
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.io.IOException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.guava.future
import kotlinx.coroutines.launch
import loom.MainActivity
import loom.R
import loom.core.Repeat
import loom.core.SubsonicClient.StarKind
import loom.data.CoverProvider
import loom.graph
import loom.widget.LoomWidget

/** Lock screen, notification, headset buttons and the car: everything outside the app. */
@OptIn(UnstableApi::class)
class PlaybackService : MediaLibraryService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private lateinit var session: MediaLibrarySession
    private lateinit var menu: CarMenu
    private val inCar = MutableStateFlow(false)
    private var chosen: CarMenu.Choice? = null

    override fun onCreate() {
        super.onCreate()
        val playback = graph.playback
        playback.restoreNow()
        val player = SessionPlayer(playback, { CoverProvider.uri(this, it) }) {
            chosen?.let { if (it.shuffle) playback.shuffleSongs(it.songs, it.source) else playback.playSongs(it.songs, it.start, it.source) }
            chosen = null
        }
        menu = CarMenu(graph) { page -> session.notifyChildrenChanged(page, Int.MAX_VALUE, null) }
        playback.onChange = player::refresh
        session = MediaLibrarySession.Builder(this, player, Callback())
            .setSessionActivity(PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
            .setPeriodicPositionUpdateEnabled(false)
            .setCommandButtonsForMediaItems(listOf(menu.queueButton))
            .build()
        setMediaNotificationProvider(
            DefaultMediaNotificationProvider.Builder(this).build().apply { setSmallIcon(R.drawable.ic_logo) },
        )
        addSession(session)
        setListener(object : Listener {
            override fun onForegroundServiceStartNotAllowedException() = playback.holdOn()
        })
        scope.launch {
            combine(playback.queue, playback.playing, graph.library.starredIds, inCar) { queue, playing, stars, car ->
                Triple(Shown(queue.current?.song?.takeIf { it.music }?.let { it.id in stars }, queue.shuffled, queue.repeat, car), queue.current?.song?.id, playing)
            }.distinctUntilChanged().collect { (shown, _, _) ->
                session.setMediaButtonPreferences(buttons(shown))
                LoomWidget.refresh(this@PlaybackService)
            }
        }
    }

    /** Only music can be a favourite. */
    private data class Shown(val favourite: Boolean?, val shuffled: Boolean, val repeat: Repeat, val car: Boolean)

    /** The phone has its own buttons for shuffle and repeat, and little room for more. */
    private fun buttons(now: Shown): List<CommandButton> = if (!now.car) listOfNotNull(now.favourite?.let(::heart)) else listOfNotNull(
        CommandButton.Builder(if (now.shuffled) CommandButton.ICON_SHUFFLE_ON else CommandButton.ICON_SHUFFLE_OFF)
            .setDisplayName(if (now.shuffled) "Turn off shuffle" else "Shuffle").setSessionCommand(SHUFFLE).build(),
        CommandButton.Builder(
            when (now.repeat) {
                Repeat.Off -> CommandButton.ICON_REPEAT_OFF
                Repeat.All -> CommandButton.ICON_REPEAT_ALL
                Repeat.One -> CommandButton.ICON_REPEAT_ONE
            },
        ).setDisplayName("Repeat").setSessionCommand(REPEAT).build(),
        now.favourite?.let(::heart),
    )

    private fun heart(on: Boolean) = CommandButton.Builder(if (on) CommandButton.ICON_HEART_FILLED else CommandButton.ICON_HEART_UNFILLED)
        .setDisplayName(if (on) "Remove from favorites" else "Add to favorites").setSessionCommand(FAVOURITE).build()

    /** Either a phone showing itself on a car's screen, or a car that runs Android by itself. */
    private val MediaSession.ControllerInfo.isCar
        get() = packageName == "com.google.android.projection.gearhead" || (packageName.startsWith("com.android.car.") && packageManager.hasSystemFeature(PackageManager.FEATURE_AUTOMOTIVE))

    private inner class Callback : MediaLibrarySession.Callback {
        override fun onConnect(session: MediaSession, controller: MediaSession.ControllerInfo): MediaSession.ConnectionResult {
            if (controller.isCar) inCar.value = true
            return MediaSession.ConnectionResult.AcceptedResultBuilder(session).setAvailableSessionCommands(
                MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS.buildUpon()
                    .add(FAVOURITE).add(SHUFFLE).add(REPEAT).add(CarMenu.QUEUE).build(),
            ).build()
        }

        override fun onDisconnected(session: MediaSession, controller: MediaSession.ControllerInfo) {
            if (controller.isCar) inCar.value = false
        }

        override fun onGetLibraryRoot(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, params: LibraryParams?): ListenableFuture<LibraryResult<MediaItem>> {
            val extras = Bundle(params?.extras ?: Bundle.EMPTY).apply {
                putBoolean(CONTENT_STYLE_SUPPORTED, true)
                putInt(MediaConstants.EXTRAS_KEY_CONTENT_STYLE_BROWSABLE, MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM)
                putInt(MediaConstants.EXTRAS_KEY_CONTENT_STYLE_PLAYABLE, MediaConstants.EXTRAS_VALUE_CONTENT_STYLE_LIST_ITEM)
                putBoolean(SEARCH_SUPPORTED, true)
            }
            val rootParams = LibraryParams.Builder()
                .setRecent(params?.isRecent == true)
                .setOffline(params?.isOffline == true)
                .setSuggested(params?.isSuggested == true)
                .setExtras(extras)
                .build()
            return Futures.immediateFuture(LibraryResult.ofItem(menu.root, rootParams))
        }

        override fun onGetChildren(
            session: MediaLibrarySession, browser: MediaSession.ControllerInfo, parentId: String, page: Int, pageSize: Int, params: LibraryParams?,
        ) = scope.future {
            if (graph.accounts.current.value == null) return@future LibraryResult.ofError(
                SessionError(SessionError.ERROR_SESSION_AUTHENTICATION_EXPIRED, "Open Loom on your phone to sign in"),
            )
            try {
                val all = menu.children(parentId) ?: return@future LibraryResult.ofError(SessionError.ERROR_BAD_VALUE)
                val from = (page.toLong() * pageSize).coerceAtMost(all.size.toLong()).toInt()
                LibraryResult.ofItemList(all.subList(from, (from.toLong() + pageSize).coerceAtMost(all.size.toLong()).toInt()), params)
            } catch (_: IOException) {
                LibraryResult.ofError(SessionError(SessionError.ERROR_IO, "Can't reach the server"))
            }
        }

        override fun onSearch(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, query: String, params: LibraryParams?) = scope.future {
            if (graph.accounts.current.value == null) return@future LibraryResult.ofError(SessionError.ERROR_SESSION_AUTHENTICATION_EXPIRED)
            val found = try {
                menu.search(query).size
            } catch (_: IOException) {
                0
            }
            session.notifySearchResultChanged(browser, query, found, params)
            LibraryResult.ofVoid(params)
        }

        override fun onGetSearchResult(
            session: MediaLibrarySession, browser: MediaSession.ControllerInfo, query: String, page: Int, pageSize: Int, params: LibraryParams?,
        ) = scope.future {
            try {
                LibraryResult.ofItemList(menu.search(query).drop((page.toLong() * pageSize).coerceAtMost(100_000).toInt()).take(pageSize), params)
            } catch (_: IOException) {
                LibraryResult.ofError(SessionError(SessionError.ERROR_IO, "Can't reach the server"))
            }
        }

        /** Something was tapped in the car. The player is told once its songs are known. */
        override fun onSetMediaItems(
            session: MediaSession, controller: MediaSession.ControllerInfo, items: List<MediaItem>, startIndex: Int, startPositionMs: Long,
        ) = scope.future {
            val item = items.first()
            val spoken = item.requestMetadata.searchQuery
            chosen = (if (spoken != null) menu.spoken(spoken) else menu.choice(item.mediaId))?.takeIf { it.songs.isNotEmpty() } ?: throw IOException("Nothing to play")
            MediaSession.MediaItemsWithStartPosition(items, startIndex, startPositionMs)
        }

        override fun onCustomCommand(
            session: MediaSession, controller: MediaSession.ControllerInfo, command: SessionCommand, args: Bundle,
        ): ListenableFuture<SessionResult> {
            if (command == CarMenu.QUEUE) return scope.future { addToQueue(args.getString(MediaConstants.EXTRA_KEY_MEDIA_ID).orEmpty()) }
            when (command) {
                SHUFFLE -> graph.playback.toggleShuffle()
                REPEAT -> graph.playback.cycleRepeat()
            }
            val song = graph.playback.queue.value.current?.song
            if (command == FAVOURITE && song?.music == true) scope.launch {
                try {
                    graph.library.setStarred(song.id, StarKind.Song, song.id !in graph.library.starredIds.value)
                } catch (_: IOException) {
                    // The heart goes back to how it was, which is the answer.
                }
            }
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }
    }

    /** A song in one of the lists of the car, in the cars that show buttons in them. */
    private suspend fun addToQueue(id: String): SessionResult {
        val choice = try {
            menu.choice(id)
        } catch (_: IOException) {
            null
        } ?: return SessionResult(SessionError.ERROR_IO)
        graph.playback.edit { it.addToQueue(listOf(choice.songs[choice.start])) }
        return SessionResult(SessionResult.RESULT_SUCCESS, Bundle().apply { putString(MESSAGE, "Added to queue") })
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onTaskRemoved(rootIntent: Intent?) {
        if (!graph.playback.playing.value) {
            graph.playback.rest()
            stopSelf()
        }
    }

    override fun onDestroy() {
        graph.playback.onChange = {}
        scope.cancel()
        session.release()
        session.player.release()
        super.onDestroy()
    }

    private companion object {
        val FAVOURITE = SessionCommand("loom.FAVOURITE", Bundle.EMPTY)
        val SHUFFLE = SessionCommand("loom.SHUFFLE", Bundle.EMPTY)
        /** What the car says after a button in a list. Media3 passes it on but has no name for it. */
        const val MESSAGE = "androidx.media.utils.extras.KEY_CUSTOM_BROWSER_ACTION_RESULT_MESSAGE"
        const val CONTENT_STYLE_SUPPORTED = "android.media.browse.CONTENT_STYLE_SUPPORTED"
        const val SEARCH_SUPPORTED = "android.media.browse.SEARCH_SUPPORTED"
        val REPEAT = SessionCommand("loom.REPEAT", Bundle.EMPTY)
    }
}
