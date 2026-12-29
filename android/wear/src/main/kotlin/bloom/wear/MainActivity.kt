package bloom.wear

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.mutableIntStateOf
import androidx.wear.ambient.AmbientLifecycleObserver
import bloom.Act

class MainActivity : ComponentActivity() {
    private val nav = Nav()
    /** Zero while the screen is on; otherwise it goes up every minute. */
    private val ambient = mutableIntStateOf(0)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        lifecycle.addObserver(
            AmbientLifecycleObserver(this, object : AmbientLifecycleObserver.AmbientLifecycleCallback {
                override fun onEnterAmbient(ambientDetails: AmbientLifecycleObserver.AmbientDetails) {
                    ambient.intValue = 1
                }

                override fun onUpdateAmbient() {
                    ambient.intValue++
                }

                override fun onExitAmbient() {
                    ambient.intValue = 0
                }
            }),
        )
        handle(intent)
        setContent { Root(graph, nav, ambient.intValue, ::finish, ::askForNotifications) }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    /** From the icon on the watch face or the Bloom tile, straight to the requested screen. */
    private fun handle(intent: Intent) {
        when (intent.getStringExtra(OPEN)) {
            OPEN_PLAYLISTS -> nav.open(Route.Playlists)
            OPEN_READY -> nav.open(Route.Ready)
            OPEN_PLAY -> {
                val now = graph.stage.seen.value?.now
                if (now?.playing != true) graph.stage.order(Act.Play)
                nav.openPlayer()
            }
            else -> if (intent.action != Intent.ACTION_MAIN) nav.openPlayer()
        }
    }

    override fun onStart() {
        super.onStart()
        graph.stage.open()
    }

    override fun onStop() {
        graph.stage.close()
        super.onStop()
    }

    /** Only needed when the watch itself plays. */
    private fun askForNotifications() {
        if (Build.VERSION.SDK_INT >= 33) requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0)
    }

    companion object {
        const val CONTROLS = "com.google.android.wearable.action.MEDIA_CONTROLS"
        const val OPEN = "bloom.wear.OPEN"
        const val OPEN_PLAY = "play"
        const val OPEN_PLAYLISTS = "playlists"
        const val OPEN_READY = "ready"
    }
}
