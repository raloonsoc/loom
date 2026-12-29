package loom.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.os.Bundle
import android.util.SizeF
import android.view.View
import android.widget.RemoteViews
import androidx.core.graphics.ColorUtils
import coil3.SingletonImageLoader
import coil3.request.SuccessResult
import coil3.request.allowHardware
import coil3.toBitmap
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import loom.MainActivity
import loom.R
import loom.core.SubsonicClient.StarKind
import loom.data.CoverSize
import loom.data.coverRequest
import loom.graph

/** Home screen widget: compact at 4x1, atmospheric tinted player at 4x2. Zero periodic wakeups. */
class LoomWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        context.graph.scope.launch { render(context, manager, ids) }
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        context.graph.scope.launch { render(context, manager, intArrayOf(id)) }
    }

    override fun onReceive(context: Context, intent: Intent) {
        super.onReceive(context, intent)
        val graph = context.graph
        val playback = graph.playback
        when (intent.action) {
            ACTION_PLAY -> {
                playback.restoreNow()
                playback.toggle()
                refresh(context)
            }
            ACTION_PREV -> {
                playback.restoreNow()
                playback.previous()
                refresh(context)
            }
            ACTION_NEXT -> {
                playback.restoreNow()
                playback.next()
                refresh(context)
            }
            ACTION_HEART -> {
                playback.restoreNow()
                val song = playback.queue.value.current?.song?.takeIf { it.music } ?: return
                val star = song.id !in graph.library.starredIds.value
                val pending = goAsync()
                graph.scope.launch {
                    try {
                        graph.library.setStarred(song.id, StarKind.Song, star)
                    } catch (_: IOException) {
                    } finally {
                        refresh(context)
                        pending.finish()
                    }
                }
            }
        }
    }

    companion object {
        private const val ACTION_PLAY = "loom.widget.PLAY"
        private const val ACTION_PREV = "loom.widget.PREV"
        private const val ACTION_NEXT = "loom.widget.NEXT"
        private const val ACTION_HEART = "loom.widget.HEART"

        private class CachedArt(val id: String?, val small: Bitmap?, val large: Bitmap?, val backdrop: Bitmap)
        @Volatile private var cachedArt: CachedArt? = null

        fun refresh(context: Context) {
            val manager = AppWidgetManager.getInstance(context)
            val ids = manager.getAppWidgetIds(ComponentName(context, LoomWidget::class.java))
            if (ids.isEmpty()) return
            context.graph.scope.launch { render(context, manager, ids) }
        }

        private suspend fun render(context: Context, manager: AppWidgetManager, ids: IntArray) {
            if (ids.isEmpty()) return
            val graph = context.graph
            val playback = graph.playback
            playback.restoreNow()
            val song = playback.queue.value.current?.song
            val playing = playback.playing.value
            val starred = song != null && song.id in graph.library.starredIds.value

            val coverId = song?.coverArt
            val artSet = cachedArt?.takeIf { it.id == coverId } ?: run {
                val art = coverId?.let { loadCover(context, it) }
                withContext(Dispatchers.Default) {
                    CachedArt(coverId, art?.let { rounded(it, 138, 30f) }, art?.let { rounded(it, 216, 44f) }, atmosphericBackdrop(art))
                }.also { cachedArt = it }
            }
            val roundedSmall = artSet.small
            val roundedLarge = artSet.large
            val backdrop = artSet.backdrop

            val openApp = PendingIntent.getActivity(
                context, 0,
                Intent(context, MainActivity::class.java).setFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            fun action(name: String, code: Int) = PendingIntent.getBroadcast(
                context, code,
                Intent(context, LoomWidget::class.java).setAction(name),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )

            val title = song?.title ?: "Loom"
            val subtitle = song?.subtitle ?: "Tap to play"
            val playIcon = if (playing) R.drawable.ic_pause else R.drawable.ic_play

            val compact = RemoteViews(context.packageName, R.layout.widget_compact).apply {
                setTextViewText(R.id.widget_title, title)
                setTextViewText(R.id.widget_subtitle, subtitle)
                if (roundedSmall != null) setImageViewBitmap(R.id.widget_cover, roundedSmall)
                else setImageViewResource(R.id.widget_cover, R.drawable.ic_logo)
                setImageViewResource(R.id.widget_play, playIcon)
                setOnClickPendingIntent(R.id.widget_cover, openApp)
                setOnClickPendingIntent(R.id.widget_meta, openApp)
                setOnClickPendingIntent(R.id.widget_prev, action(ACTION_PREV, 1))
                setOnClickPendingIntent(R.id.widget_play, action(ACTION_PLAY, 2))
                setOnClickPendingIntent(R.id.widget_next, action(ACTION_NEXT, 3))
            }

            val atmospheric = RemoteViews(context.packageName, R.layout.widget_atmospheric).apply {
                setImageViewBitmap(R.id.widget_backdrop, backdrop)
                setTextViewText(R.id.widget_title, title)
                setTextViewText(R.id.widget_subtitle, subtitle)
                if (roundedLarge != null) setImageViewBitmap(R.id.widget_cover, roundedLarge)
                else setImageViewResource(R.id.widget_cover, R.drawable.ic_logo)
                setImageViewResource(R.id.widget_play, playIcon)
                setViewVisibility(R.id.widget_heart, if (song?.music == false) View.INVISIBLE else View.VISIBLE)
                setImageViewResource(R.id.widget_heart, if (starred) R.drawable.ic_favourite_filled else R.drawable.ic_favourite)
                setOnClickPendingIntent(R.id.widget_cover, openApp)
                setOnClickPendingIntent(R.id.widget_meta, openApp)
                setOnClickPendingIntent(R.id.widget_logo, openApp)
                setOnClickPendingIntent(R.id.widget_prev, action(ACTION_PREV, 11))
                setOnClickPendingIntent(R.id.widget_play, action(ACTION_PLAY, 12))
                setOnClickPendingIntent(R.id.widget_next, action(ACTION_NEXT, 13))
                setOnClickPendingIntent(R.id.widget_heart, action(ACTION_HEART, 14))
            }

            val responsive = RemoteViews(mapOf(SizeF(220f, 56f) to compact, SizeF(220f, 118f) to atmospheric))
            for (id in ids) manager.updateAppWidget(id, responsive)
        }

        private suspend fun loadCover(context: Context, coverId: String): Bitmap? = withContext(Dispatchers.IO) {
            val req = coverRequest(context, coverId, CoverSize.Small) ?: return@withContext null
            val res = SingletonImageLoader.get(context).execute(req.newBuilder().allowHardware(false).build())
            (res as? SuccessResult)?.image?.toBitmap()
        }

        private fun rounded(src: Bitmap, size: Int, radius: Float): Bitmap {
            val scaled = Bitmap.createScaledBitmap(src, size, size, true)
            val out = Bitmap.createBitmap(size, size, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(out)
            val path = Path().apply { addRoundRect(RectF(0f, 0f, size.toFloat(), size.toFloat()), radius, radius, Path.Direction.CW) }
            canvas.clipPath(path)
            canvas.drawBitmap(scaled, 0f, 0f, Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG))
            if (scaled !== src) scaled.recycle()
            return out
        }

        /** Soft tinted backdrop matching Loom's atmospheric player, derived from the cover art. */
        private fun atmosphericBackdrop(cover: Bitmap?): Bitmap {
            val w = 320
            val h = 180
            val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            val canvas = Canvas(out)
            val c1: Int
            val c2: Int
            if (cover != null) {
                val tiny = Bitmap.createScaledBitmap(cover, 4, 4, true)
                c1 = tone(tiny.getPixel(1, 1))
                c2 = tone(tiny.getPixel(2, 2))
                tiny.recycle()
            } else {
                c1 = Color.argb(110, 250, 69, 171)
                c2 = Color.argb(95, 79, 70, 229)
            }
            val base = Paint().apply {
                shader = LinearGradient(0f, 0f, w.toFloat(), h.toFloat(), Color.rgb(29, 21, 34), Color.rgb(20, 20, 25), Shader.TileMode.CLAMP)
            }
            canvas.drawRect(0f, 0f, w.toFloat(), h.toFloat(), base)
            val glow1 = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                shader = RadialGradient(w * 0.14f, h * 0.22f, w * 0.62f, c1, Color.TRANSPARENT, Shader.TileMode.CLAMP)
            }
            val glow2 = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                shader = RadialGradient(w * 0.88f, h * 0.85f, w * 0.62f, c2, Color.TRANSPARENT, Shader.TileMode.CLAMP)
            }
            canvas.drawRect(0f, 0f, w.toFloat(), h.toFloat(), glow1)
            canvas.drawRect(0f, 0f, w.toFloat(), h.toFloat(), glow2)
            return out
        }

        private fun tone(pixel: Int): Int {
            val hsl = FloatArray(3)
            ColorUtils.colorToHSL(pixel, hsl)
            hsl[1] = hsl[1].coerceIn(0.35f, 0.85f)
            hsl[2] = hsl[2].coerceIn(0.32f, 0.56f)
            return ColorUtils.setAlphaComponent(ColorUtils.HSLToColor(hsl), 125)
        }
    }
}
