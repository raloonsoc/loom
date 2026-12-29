package bloom.wear

import android.app.PendingIntent
import android.content.Intent
import androidx.annotation.OptIn
import androidx.media3.common.util.UnstableApi
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import bloom.playback.SessionPlayer

/** Keeps the music going when Bloom is not on the watch's screen, and lets headphones control it. */
@OptIn(UnstableApi::class)
class PlayerService : MediaSessionService() {
    private lateinit var session: MediaSession

    override fun onCreate() {
        super.onCreate()
        val playback = graph.playback
        playback.restoreNow()
        val player = SessionPlayer(playback, { null })
        playback.onChange = player::refresh
        session = MediaSession.Builder(this, player)
            .setSessionActivity(
                PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).setAction(MainActivity.CONTROLS), PendingIntent.FLAG_IMMUTABLE),
            )
            .setPeriodicPositionUpdateEnabled(false).build()
        setMediaNotificationProvider(DefaultMediaNotificationProvider.Builder(this).build().apply { setSmallIcon(R.drawable.ic_logo) })
        addSession(session)
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo) = session

    override fun onDestroy() {
        graph.playback.onChange = {}
        session.release()
        session.player.release()
        super.onDestroy()
    }
}
