package bloom.wear

import android.app.Application
import android.content.Context
import bloom.Engine
import bloom.Kept
import bloom.playback.AudioStore
import coil3.ImageLoader
import coil3.SingletonImageLoader
import coil3.memory.MemoryCache
import coil3.request.allowRgb565
import coil3.request.crossfade
import okhttp3.OkHttpClient

class WearApp : Application(), SingletonImageLoader.Factory {
    lateinit var graph: Graph
        private set

    override fun onCreate() {
        super.onCreate()
        graph = Graph(this)
        ReadyJob.plan(this)
    }

    override fun newImageLoader(context: Context) = ImageLoader.Builder(context)
        .components {
            add(ArtKeyer)
            add(ArtFetcher.Factory(graph.covers))
        }
        .memoryCache { MemoryCache.Builder().maxSizeBytes(12L * 1024 * 1024).build() }
        .diskCache(null)
        .allowRgb565(true)
        .crossfade(140)
        .build()
}

class Graph(app: Application) : Engine(app) {
    override val watch get() = true
    override val service get() = PlayerService::class.java
    override val downloads = object : Kept {}
    override val connected get() = super.connected || phone.near.value == true

    val wifi = Wifi(app)
    override val http: OkHttpClient by lazy { wifi.route(OkHttpClient.Builder()).build() }
    val phone: Phone by lazy { phone(app) }
    override val audio by lazy { AudioStore(this) { http -> RouteFactory(http, phone, wifi) } }
    val covers by lazy { Covers(this) }
    val lists by lazy { Lists(this) }
    val stage by lazy { Stage(this) }
}

val Context.graph get() = (applicationContext as WearApp).graph
