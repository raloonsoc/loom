package bloom

import android.app.Application
import android.app.Service
import bloom.core.Playlist
import bloom.data.Accounts
import bloom.data.Database
import bloom.data.ForYou
import bloom.data.JsonFiles
import bloom.data.Library
import bloom.data.Link
import bloom.data.Network
import bloom.data.Plays
import bloom.data.Settings
import bloom.playback.AudioStore
import bloom.playback.Joins
import bloom.playback.Playback
import java.io.File
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import okhttp3.OkHttpClient

/** Songs kept on the device for good. The watch has none. */
interface Kept {
    fun fileOf(song: String): File? = null
    suspend fun playlistChanged(playlist: Playlist) {}
    suspend fun remove(listId: String) {}
}

/** Everything that outlives a screen. Built lazily so opening the app only pays for what it shows. */
abstract class Engine(val app: Application) {
    val scope = CoroutineScope(
        SupervisorJob() + Dispatchers.Main.immediate + CoroutineExceptionHandler { _, error ->
            android.util.Log.w("Bloom", "Background work failed", error)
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
    open val audio by lazy { AudioStore(this) }
    val joins by lazy { Joins(this) }
    val playback: Playback by lazy { Playback(this) }
}
