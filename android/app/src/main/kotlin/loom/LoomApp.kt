package loom

import android.app.Application
import android.content.Context
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.disk.DiskCache
import coil3.memory.MemoryCache
import coil3.network.okhttp.OkHttpNetworkFetcherFactory
import coil3.request.allowRgb565
import coil3.request.crossfade
import loom.data.Downloads
import loom.data.Recaps
import loom.playback.PlaybackService
import loom.watch.Watches
import okio.Path.Companion.toOkioPath

class LoomApp : Application(), SingletonImageLoader.Factory {
    lateinit var graph: Graph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = Graph(this)
    }

    override fun newImageLoader(context: Context) = ImageLoader.Builder(context)
        .components { add(OkHttpNetworkFetcherFactory({ graph.http })) }
        .memoryCache { MemoryCache.Builder().maxSizePercent(context, 0.15).build() }
        .diskCache {
            DiskCache.Builder().directory(filesDir.resolve("covers").toOkioPath())
                .maxSizeBytes(200L * 1024 * 1024).build()
        }
        .allowRgb565(true)
        .crossfade(120)
        .build()
}

class Graph(app: Application) : Engine(app) {
    override val watch get() = false
    override val service get() = PlaybackService::class.java
    override val downloads by lazy { Downloads(this) }
    val recaps by lazy { Recaps(this) }
    val watches by lazy { Watches(this) }
}

val Context.graph get() = (applicationContext as LoomApp).graph
