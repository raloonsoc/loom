package loom

import android.app.Application
import android.app.Service
import java.io.File
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import loom.core.DownloadKey
import loom.core.Playlist
import loom.data.Accounts
import loom.data.Database
import loom.data.ForYou
import loom.data.HomePage
import loom.data.JsonFiles
import loom.data.Library
import loom.data.Link
import loom.data.Network
import loom.data.Plays
import loom.data.Settings
import loom.playback.AudioStore
import loom.playback.Joins
import loom.playback.Playback
import okhttp3.OkHttpClient

/** Songs kept on the device for good. The watch has none. */
interface Kept {
    fun fileOf(song: String): File? = null
    suspend fun playlistChanged(playlist: Playlist) {}
    suspend fun remove(list: DownloadKey) {}
}

/** Everything that outlives a screen. Built lazily so opening the app only pays for what it shows. */
abstract class Engine(val app: Application) {
    val scope = CoroutineScope(
        SupervisorJob() + Dispatchers.Main.immediate + CoroutineExceptionHandler { _, error ->
            android.util.Log.w("Loom", "Background work failed", error)
        },
    )

    /** On the watch the phone does the talking with the server that is not needed to hear the music. */
    abstract val watch: Boolean
    abstract val service: Class<out Service>
    abstract val downloads: Kept

    open val http: OkHttpClient by lazy { OkHttpClient.Builder().connectTimeout(10, TimeUnit.SECONDS).build() }
    /** Whether songs that are not here can be fetched. */
    open val connected get() = network.link.value != Link.None
    val settings by lazy { Settings(app, watch) }
    val database by lazy { Database(app) }
    val files by lazy { JsonFiles(app.filesDir.resolve("library")) }
    val network by lazy { Network(app) }
    val accounts by lazy { Accounts(app, { http }) }
    val plays by lazy { Plays(this) }
    val library: Library by lazy { Library(this) }
    val forYou by lazy { ForYou(this) }
    val home by lazy { HomePage(this) }
    open val audio by lazy { AudioStore(this) }
    val joins by lazy { Joins(this) }
    val playback: Playback by lazy { Playback(this) }
}
