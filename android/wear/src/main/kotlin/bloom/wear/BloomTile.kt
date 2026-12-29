package bloom.wear

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RadialGradient
import android.graphics.Shader
import androidx.wear.protolayout.ActionBuilders
import androidx.wear.protolayout.ColorBuilders.argb
import androidx.wear.protolayout.DimensionBuilders.dp
import androidx.wear.protolayout.DimensionBuilders.expand
import androidx.wear.protolayout.DimensionBuilders.sp
import androidx.wear.protolayout.DimensionBuilders.wrap
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.LayoutElementBuilders.Box
import androidx.wear.protolayout.LayoutElementBuilders.Column
import androidx.wear.protolayout.LayoutElementBuilders.FontStyle
import androidx.wear.protolayout.LayoutElementBuilders.Image
import androidx.wear.protolayout.LayoutElementBuilders.Row
import androidx.wear.protolayout.LayoutElementBuilders.Spacer
import androidx.wear.protolayout.LayoutElementBuilders.Text
import androidx.wear.protolayout.ModifiersBuilders.Background
import androidx.wear.protolayout.ModifiersBuilders.Clickable
import androidx.wear.protolayout.ModifiersBuilders.Corner
import androidx.wear.protolayout.ModifiersBuilders.Modifiers
import androidx.wear.protolayout.ModifiersBuilders.Padding
import androidx.wear.protolayout.ResourceBuilders
import androidx.wear.protolayout.ResourceBuilders.AndroidImageResourceByResId
import androidx.wear.protolayout.ResourceBuilders.ImageResource
import androidx.wear.protolayout.ResourceBuilders.InlineImageResource
import androidx.wear.protolayout.ResourceBuilders.Resources
import androidx.wear.protolayout.TimelineBuilders.Timeline
import androidx.wear.protolayout.TimelineBuilders.TimelineEntry
import androidx.wear.tiles.RequestBuilders
import androidx.wear.tiles.TileBuilders.Tile
import androidx.wear.tiles.TileService
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import java.nio.ByteBuffer

/** Full-bleed cover art tile matching Bloom's native Wear OS player. */
class BloomTile : TileService() {
    override fun onTileRequest(requestParams: RequestBuilders.TileRequest): ListenableFuture<Tile> {
        val now = graph.stage.seen.value?.now
        val local = graph.playback.queue.value.current?.song
        val song = now?.song ?: local
        val playing = now?.playing ?: graph.playback.playing.value

        val title = song?.title ?: "Bloom"
        val subtitle = song?.subtitle ?: "Tap to play"
        val coverKey = song?.coverArt?.let { "bg:$it" } ?: "bg:default"

        val layout = Box.Builder()
            .setWidth(expand())
            .setHeight(expand())
            .addContent(
                Image.Builder()
                    .setResourceId(RES_BG)
                    .setWidth(expand())
                    .setHeight(expand())
                    .setContentScaleMode(LayoutElementBuilders.CONTENT_SCALE_MODE_CROP)
                    .build(),
            )
            .addContent(
                Column.Builder()
                    .setWidth(expand())
                    .setHeight(expand())
                    .setHorizontalAlignment(LayoutElementBuilders.HORIZONTAL_ALIGN_CENTER)
                    .setModifiers(
                        Modifiers.Builder()
                            .setPadding(Padding.Builder().setTop(dp(18f)).setBottom(dp(18f)).setStart(dp(18f)).setEnd(dp(18f)).build())
                            .build(),
                    )
                    .addContent(
                        Image.Builder()
                            .setResourceId(RES_LOGO)
                            .setWidth(dp(20f))
                            .setHeight(dp(20f))
                            .build(),
                    )
                    .addContent(Spacer.Builder().setHeight(expand()).build())
                    .addContent(
                        Text.Builder()
                            .setText(title)
                            .setMaxLines(1)
                            .setOverflow(LayoutElementBuilders.TEXT_OVERFLOW_ELLIPSIZE_END)
                            .setFontStyle(
                                FontStyle.Builder()
                                    .setSize(sp(17f))
                                    .setWeight(LayoutElementBuilders.FONT_WEIGHT_BOLD)
                                    .setColor(argb(0xFFF5F5F7.toInt()))
                                    .build(),
                            )
                            .build(),
                    )
                    .addContent(Spacer.Builder().setHeight(dp(2f)).build())
                    .addContent(
                        Text.Builder()
                            .setText(subtitle)
                            .setMaxLines(1)
                            .setOverflow(LayoutElementBuilders.TEXT_OVERFLOW_ELLIPSIZE_END)
                            .setFontStyle(
                                FontStyle.Builder()
                                    .setSize(sp(12f))
                                    .setColor(argb(0xB8FFFFFF.toInt()))
                                    .build(),
                            )
                            .build(),
                    )
                    .addContent(Spacer.Builder().setHeight(expand()).build())
                    .addContent(
                        Row.Builder()
                            .setWidth(wrap())
                            .setHeight(wrap())
                            .setVerticalAlignment(LayoutElementBuilders.VERTICAL_ALIGN_CENTER)
                            .addContent(circleButton(RES_PLAYLISTS, 42f, 19f, 0x26FFFFFF, 0xFFF5F5F7.toInt(), MainActivity.OPEN_PLAYLISTS))
                            .addContent(Spacer.Builder().setWidth(dp(12f)).build())
                            .addContent(
                                circleButton(
                                    if (playing) RES_PAUSE else RES_PLAY,
                                    56f, 24f, 0xFFFA45AB.toInt(), 0xFF111111.toInt(), MainActivity.OPEN_PLAY,
                                ),
                            )
                            .addContent(Spacer.Builder().setWidth(dp(12f)).build())
                            .addContent(circleButton(RES_OFFLINE, 42f, 19f, 0x26FFFFFF, 0xFFF5F5F7.toInt(), MainActivity.OPEN_READY))
                            .build(),
                    )
                    .build(),
            )
            .build()

        val tile = Tile.Builder()
            .setResourcesVersion(coverKey)
            .setTileTimeline(
                Timeline.Builder()
                    .addTimelineEntry(TimelineEntry.Builder().setLayout(LayoutElementBuilders.Layout.Builder().setRoot(layout).build()).build())
                    .build(),
            )
            .build()
        return Futures.immediateFuture(tile)
    }

    override fun onTileResourcesRequest(requestParams: RequestBuilders.ResourcesRequest): ListenableFuture<Resources> {
        val coverId = requestParams.version.removePrefix("bg:").takeIf { it.isNotEmpty() && it != "default" }
        val bg = buildBackground(coverId)
        val buf = ByteBuffer.allocate(bg.byteCount)
        bg.copyPixelsToBuffer(buf)
        val w = bg.width
        val h = bg.height
        bg.recycle()

        val resources = Resources.Builder()
            .setVersion(requestParams.version)
            .addIdToImageMapping(
                RES_BG,
                ImageResource.Builder()
                    .setInlineResource(
                        InlineImageResource.Builder()
                            .setData(buf.array())
                            .setWidthPx(w)
                            .setHeightPx(h)
                            .setFormat(ResourceBuilders.IMAGE_FORMAT_RGB_565)
                            .build(),
                    )
                    .build(),
            )
            .addIdToImageMapping(RES_LOGO, resImage(R.drawable.ic_logo))
            .addIdToImageMapping(RES_PLAY, resImage(R.drawable.ic_play))
            .addIdToImageMapping(RES_PAUSE, resImage(R.drawable.ic_pause))
            .addIdToImageMapping(RES_PLAYLISTS, resImage(R.drawable.ic_playlist_01))
            .addIdToImageMapping(RES_OFFLINE, resImage(R.drawable.ic_download))
            .build()
        return Futures.immediateFuture(resources)
    }

    private fun resImage(resId: Int) = ImageResource.Builder()
        .setAndroidResourceByResId(AndroidImageResourceByResId.Builder().setResourceId(resId).build())
        .build()

    private fun circleButton(resId: String, sizeDp: Float, iconDp: Float, bgArgb: Int, tintArgb: Int, target: String): LayoutElementBuilders.LayoutElement {
        val launch = ActionBuilders.LaunchAction.Builder()
            .setAndroidActivity(
                ActionBuilders.AndroidActivity.Builder()
                    .setPackageName(packageName)
                    .setClassName(MainActivity::class.java.name)
                    .addKeyToExtraMapping(MainActivity.OPEN, ActionBuilders.AndroidStringExtra.Builder().setValue(target).build())
                    .build(),
            )
            .build()
        return Box.Builder()
            .setWidth(dp(sizeDp))
            .setHeight(dp(sizeDp))
            .setHorizontalAlignment(LayoutElementBuilders.HORIZONTAL_ALIGN_CENTER)
            .setVerticalAlignment(LayoutElementBuilders.VERTICAL_ALIGN_CENTER)
            .setModifiers(
                Modifiers.Builder()
                    .setBackground(
                        Background.Builder()
                            .setColor(argb(bgArgb))
                            .setCorner(Corner.Builder().setRadius(dp(sizeDp / 2f)).build())
                            .build(),
                    )
                    .setClickable(Clickable.Builder().setId(target).setOnClick(launch).build())
                    .build(),
            )
            .addContent(
                Image.Builder()
                    .setResourceId(resId)
                    .setWidth(dp(iconDp))
                    .setHeight(dp(iconDp))
                    .setColorFilter(LayoutElementBuilders.ColorFilter.Builder().setTint(argb(tintArgb)).build())
                    .build(),
            )
            .build()
    }

    private fun buildBackground(coverId: String?): Bitmap {
        val size = 240
        val out = Bitmap.createBitmap(size, size, Bitmap.Config.RGB_565)
        val canvas = Canvas(out)
        val file = coverId?.let { graph.covers.cached(Art(it, Art.CARD)) ?: graph.covers.cached(Art(it, Art.ROW)) }
        val raw = file?.let { BitmapFactory.decodeFile(it.path) }
        if (raw != null) {
            val scaled = Bitmap.createScaledBitmap(raw, size, size, true)
            canvas.drawBitmap(scaled, 0f, 0f, Paint(Paint.FILTER_BITMAP_FLAG))
            if (scaled !== raw) scaled.recycle()
            raw.recycle()
        } else {
            canvas.drawColor(Color.rgb(24, 16, 36))
            val g1 = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                shader = RadialGradient(size * 0.28f, size * 0.25f, size * 0.65f, Color.argb(180, 250, 69, 171), Color.TRANSPARENT, Shader.TileMode.CLAMP)
            }
            val g2 = Paint(Paint.ANTI_ALIAS_FLAG).apply {
                shader = RadialGradient(size * 0.78f, size * 0.68f, size * 0.65f, Color.argb(165, 79, 70, 229), Color.TRANSPARENT, Shader.TileMode.CLAMP)
            }
            canvas.drawRect(0f, 0f, size.toFloat(), size.toFloat(), g1)
            canvas.drawRect(0f, 0f, size.toFloat(), size.toFloat(), g2)
        }
        val shade = Paint().apply {
            shader = LinearGradient(
                0f, 0f, 0f, size.toFloat(),
                intArrayOf(Color.argb(70, 0, 0, 0), Color.argb(155, 0, 0, 0), Color.argb(235, 0, 0, 0)),
                floatArrayOf(0f, 0.54f, 1f),
                Shader.TileMode.CLAMP,
            )
        }
        canvas.drawRect(0f, 0f, size.toFloat(), size.toFloat(), shade)
        return out
    }

    companion object {
        private const val RES_BG = "bg"
        private const val RES_LOGO = "logo"
        private const val RES_PLAY = "play"
        private const val RES_PAUSE = "pause"
        private const val RES_PLAYLISTS = "playlists"
        private const val RES_OFFLINE = "offline"
    }
}
