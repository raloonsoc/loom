package bloom.ui

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import bloom.Graph
import bloom.R
import bloom.core.Recap
import bloom.core.Song
import java.time.format.DateTimeFormatter
import java.time.format.TextStyle as NameStyle
import java.time.Month
import java.util.Locale
import kotlin.math.PI
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** The pages with something to tell; the rest are left out. */
fun recapPages(graph: Graph, recap: Recap): List<RecapPage> = buildList {
    val songs = recap.songs.map { it.song }
    add(RecapPage(Pink, DEEP, songs[1], 9f) { Days(recap, it) })
    add(RecapPage(Color(0xFF17171A), Color.White, recap.artist.best) { Star(recap, it) })
    add(RecapPage(Color(0xFF3A1206), Color.White, songs[0], 10f) { TopSongs(recap, it) })
    recap.streak?.let { streak -> add(RecapPage(Color(0xFF6A35D9), Color.White, songs[2]) { InARow(streak, recap.year, it) }) }
    add(RecapPage(Color(0xFF141A4D), Color.White, null) { Hours(recap.hours, it) })
    recap.craze?.let { craze -> add(RecapPage(Color(0xFF0B5D4E), Color.White, craze.song) { Again(craze, it) }) }
    if (recap.months.count { it != null } >= 3) add(RecapPage(Color(0xFFF5F5F7), Color(0xFF18181B), songs[3], 9f) { Months(recap.months, it) })
    add(RecapPage(Color(0xFF0D0D0F), Color.White, songs[0]) { Share(graph, recap, it) })
}

private val HUGE = TextStyle(fontFamily = Inter, fontWeight = FontWeight.Bold, letterSpacing = (-0.035).em, lineHeight = 1.04.em)
private val NOTE = TextStyle(fontFamily = Inter, fontWeight = FontWeight.Medium, fontSize = 18.sp, lineHeight = 25.sp)
private val DAY = DateTimeFormatter.ofPattern("d MMMM", Locale.ENGLISH)
private val SHORT_DAY = DateTimeFormatter.ofPattern("d MMM", Locale.ENGLISH)

/** Comes up into its place at [from]. */
private fun Modifier.rise(moment: Moment, from: Float) = graphicsLayer {
    val part = moment.at(from)
    alpha = part
    translationY = (1 - part) * 44.dp.toPx()
}

/** As large as fits in [lines] without breaking a word, up to [size]. [shown] can change as long as it is no wider than [text]. */
@Composable
private fun Huge(text: String, size: Int, color: Color, modifier: Modifier = Modifier, lines: Int = 1, shown: () -> String = { text }) =
    BoxWithConstraints(modifier.fillMaxWidth()) {
        val measurer = rememberTextMeasurer()
        val width = constraints.maxWidth
        val style = remember(text, width, lines) {
            val longest = text.split(' ', '\n').maxBy { it.length }
            generateSequence(size.toFloat()) { it * 0.94f }.takeWhile { it > 20 }.map { HUGE.copy(fontSize = it.sp, fontFeatureSettings = "tnum".takeIf { lines == 1 && text[0].isDigit() }) }
                .firstOrNull {
                    measurer.measure(longest, it, softWrap = false, maxLines = 1).size.width <= width &&
                        !measurer.measure(text, it, TextOverflow.Clip, maxLines = lines, constraints = Constraints(maxWidth = width)).hasVisualOverflow
                } ?: HUGE.copy(fontSize = 20.sp)
        }
        Text(shown(), style = style, color = color, maxLines = lines, overflow = TextOverflow.Ellipsis)
    }

/** Counts up to [value] as the page starts. */
@Composable
private fun Counting(value: Long, moment: Moment, from: Float, length: Float, size: Int, color: Color, modifier: Modifier = Modifier, text: (Long) -> String) {
    val now by remember(value) { derivedStateOf { (value * moment.at(from, length)).toLong().let { if (moment.now > from + length) value else it } } }
    Huge(text(value), size, color, modifier.rise(moment, from)) { text(now) }
}

@Composable
private fun ColumnScope.Fill() = Spacer(Modifier.weight(1f))

/** From one side of the screen to the other, over the margins of the page. */
@Composable
private fun Wide(modifier: Modifier, content: @Composable () -> Unit) = BoxWithConstraints(modifier) {
    Box(Modifier.requiredWidth(maxWidth + 44.dp).align(Alignment.Center)) { content() }
}

@Composable
private fun Days(recap: Recap, moment: Moment) = RecapColumn {
    val most = remember(recap) { recap.days.max() }
    val best = recap.days.indexOfFirst { it == most }
    val lengths = remember(recap) { recap.days.map { sqrt(it / most) } }
    Wide(Modifier.weight(1f).fillMaxWidth()) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Canvas(Modifier.fillMaxSize()) {
                val unit = min(size.width, size.height) / 360
                val radius = 88 * unit
                // It grows around like the hand of a clock, and then hardly moves.
                val hand = moment.at(0.2f, 2.4f) * (lengths.size + 24)
                val turn = moment.now * 1.2f - (1 - moment.at(0.2f, 2.4f)) * 50
                fun line(i: Int, length: Float, color: Color, width: Float) {
                    val angle = (i * 360f / lengths.size + turn - 90) * PI.toFloat() / 180
                    val way = Offset(cos(angle), sin(angle))
                    drawLine(color, center + way * radius, center + way * (radius + length * unit), width * unit, StrokeCap.Round)
                }
                lengths.forEachIndexed { i, length -> if (i != best) line(i, 2 + 70 * length * ((hand - i) / 24).coerceIn(0f, 1f), DEEP, 1.25f) }
                line(best, 2 + 80 * moment.jump(2f, 0.7f), Color.White, 3f)
            }
            Column(Modifier.graphicsLayer { alpha = moment.at(2f); scaleX = 0.7f + 0.3f * moment.jump(2f); scaleY = scaleX }, horizontalAlignment = Alignment.CenterHorizontally) {
                Text("Biggest day", style = Type.item, color = DEEP)
                Text(recap.biggest.format(SHORT_DAY), style = Type.heading, color = Color.White)
            }
        }
    }
    Counting(recap.minutes, moment, 0.2f, 2.2f, 76, Color.White) { "%,d".format(Locale.US, it) }
    val hours = recap.minutes / 60
    val whole = listOfNotNull(
        count((hours / 24).toInt(), "day").takeIf { hours >= 24 }, count((hours % 24).toInt(), "hour").takeIf { hours % 24 > 0 },
    ).joinToString(" and ")
    Text("minutes of music. That is $whole without stopping.", Modifier.padding(top = 6.dp).rise(moment, 1.2f), style = NOTE, color = DEEP)
}

@Composable
private fun Star(recap: Recap, moment: Moment) {
    val star = recap.artist
    CoverBox(
        star.picture ?: star.best.coverArt ?: recap.songs[0].song.coverArt,
        Modifier.fillMaxSize().graphicsLayer {
            val scale = 1.02f + 0.25f * (1 - moment.at(0f, 1.6f)) + moment.now * 0.008f
            scaleX = scale
            scaleY = scale
        }, RectangleShape, R.drawable.ic_user_02, large = true, iconSize = 96.dp,
    )
    Box(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to Color(0x99000000), 0.3f to Color.Transparent, 0.42f to Color.Transparent, 1f to Color(0xE6000000))))
    RecapColumn {
        Fill()
        Text("Your artist of the year", Modifier.rise(moment, 0.5f), style = NOTE, color = Color.White)
        Huge(star.name, 104, Color.White, Modifier.padding(vertical = 8.dp).rise(moment, 0.8f), lines = 2)
        Text(
            "${count(star.plays, "play")} across ${count(star.songs, "song")}. You came back ${star.days} days out of ${recap.days.size}.",
            Modifier.rise(moment, 1.3f), style = NOTE, color = Color.White,
        )
    }
}

@Composable
private fun TopSongs(recap: Recap, moment: Moment) = RecapColumn {
    val best = recap.songs[0]
    // From the fifth to the first, which takes the empty space above.
    Box(Modifier.weight(1f).fillMaxWidth()) {
        Huge("Your top songs", 60, Color.White, Modifier.align(Alignment.BottomStart).padding(bottom = 20.dp).graphicsLayer {
            alpha = moment.at(0.2f) * (1 - moment.at(2f, 0.4f))
        }, lines = 2)
        Wide(Modifier.fillMaxSize()) {
            CoverBox(best.song.coverArt, Modifier.fillMaxSize().drawWithContent {
                clipRect(top = size.height * (1 - moment.at(2.1f, 0.9f))) { this@drawWithContent.drawContent() }
            }.graphicsLayer {
                scaleX = 1.3f - 0.28f * moment.at(2.1f, 1.6f) + moment.now * 0.006f
                scaleY = scaleX
            }, RectangleShape, large = true)
        }
    }
    Row(Modifier.padding(top = 14.dp, bottom = 12.dp).rise(moment, 2.5f), Arrangement.spacedBy(14.dp), Alignment.Bottom) {
        Column(Modifier.weight(1f)) {
            Huge(best.song.title, 30, Color.White, lines = 2)
            Line(best.song.subtitle, Type.item, FAINT, Modifier.padding(top = 4.dp))
        }
        Column(horizontalAlignment = Alignment.End) {
            Text("%,d".format(Locale.US, best.plays), style = HUGE.copy(fontSize = 38.sp), color = Color.White)
            Text("plays", style = Type.item, color = FAINT)
        }
    }
    recap.songs.drop(1).forEachIndexed { i, one ->
        Row(Modifier.padding(vertical = 6.dp).rise(moment, 0.4f + (3 - i) * 0.4f), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Text("${i + 2}", Modifier.width(14.dp), style = Type.button, color = Color.White)
            Cover(one.song.coverArt, 42.dp, shape = RoundedCornerShape(9.dp))
            Column(Modifier.weight(1f)) {
                Line(one.song.title, Type.button, Color.White)
                Line(one.song.subtitle, Type.small, FAINT)
            }
            Text(count(one.plays, "play"), style = Type.digits, color = FAINT)
        }
    }
}

private val FAINT = Color(0xB8FFFFFF)

private fun strong(before: String, middle: String, after: String, color: Color = Color.Unspecified) = buildAnnotatedString {
    append(before)
    withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = color)) { append(middle) }
    append(after)
}

@Composable
private fun InARow(streak: Recap.Streak, year: Int, moment: Moment) = RecapColumn {
    val before = min(9, (streak.from.toEpochDay() - Recap.first(year).toEpochDay()).toInt())
    val after = min(5, (Recap.last(year).toEpochDay() - streak.to.toEpochDay()).toInt())
    val total = before + streak.days + after
    // However long it is, the dots light up in the same time.
    val each = 2f / streak.days
    Canvas(Modifier.weight(1f).fillMaxWidth().padding(vertical = 14.dp)) {
        var columns = 7
        while (ceil(total / columns.toFloat()) * (size.width / columns) > size.height) columns++
        val cell = size.width / columns
        val rows = (total + columns - 1) / columns
        val top = (size.height - rows * cell) / 2
        repeat(total) { i ->
            val at = Offset((i % columns + 0.5f) * cell, top + (i / columns + 0.5f) * cell)
            val r = cell * 0.4f
            drawCircle(Color.White.copy(alpha = 0.18f * moment.at(0.2f)), r, at)
            val n = i - before
            if (n in 0 until streak.days) {
                val part = moment.jump(0.5f + n * each, 0.45f)
                // Once lit, a wave goes over them now and then.
                val wave = max(0f, 1 - kotlin.math.abs((moment.now - 3.4f) * 26 - (i % columns + i / columns) * 1.2f) / 3)
                if (part > 0) drawCircle(Color.White, r * part * (1 - 0.3f * wave), at)
            }
        }
    }
    Counting(streak.days.toLong(), moment, 0.5f, 2.2f, 78, Color.White) { "$it days" }
    Text(
        "in a row with music. From ${streak.from.format(DAY)} to ${streak.to.format(DAY)}, not one day off.",
        Modifier.padding(top = 10.dp).rise(moment, 1.4f), style = NOTE, color = Color.White,
    )
}

private fun hour(h: Int) = "${(h + 11) % 12 + 1}\u00A0${if (h < 12) "am" else "pm"}"

@Composable
private fun Hours(hours: List<Float>, moment: Moment) = RecapColumn {
    val most = hours.max()
    val best = hours.indexOf(most)
    val quiet = hours.indexOf(hours.min())
    val kind = when (best) {
        in 5..11 -> "a morning"
        in 12..17 -> "an afternoon"
        in 18..21 -> "an evening"
        else -> "a night"
    }
    Huge("You are $kind listener", 50, Color.White, Modifier.padding(top = 14.dp).rise(moment, 0.3f), lines = 3)
    Canvas(Modifier.weight(1f).fillMaxWidth().padding(top = 28.dp)) {
        val gap = 3.dp.toPx()
        val w = (size.width - gap * 23) / 24
        hours.forEachIndexed { i, minutes ->
            val part = minutes / most
            val sway = 1 - 0.03f * part * (1 + sin(moment.now * 2.2f + i * 0.7f)) * moment.at(2f, 1f)
            val h = max(3.dp.toPx(), size.height * part * moment.jump(0.6f + i * 0.045f, 0.8f).coerceAtMost(1.04f) * sway / 1.04f)
            val color = if (i == best) lerp(Color(0xFF8FA2FF), Pink, moment.at(1.9f)) else Color(0xFF8FA2FF).copy(alpha = 0.25f + 0.6f * part)
            drawRoundRect(color, Offset(i * (w + gap), size.height - h), Size(w, h), CornerRadius(4.dp.toPx()))
        }
    }
    Row(Modifier.fillMaxWidth().padding(top = 8.dp), Arrangement.SpaceBetween) {
        listOf("00", "06", "12", "18", "23").forEach { Text(it, style = Type.digits, color = FAINT) }
    }
    val end = if (hours[quiet] < most * 0.1f) ". At ${hour(quiet)}, almost nothing." else "."
    Text(strong("Your busiest hour is ", hour(best), end, Color(0xFFFF7CC4)), Modifier.padding(top = 24.dp).rise(moment, 1.9f), style = NOTE, color = Color.White)
}

private fun lerp(a: Color, b: Color, part: Float) = androidx.compose.ui.graphics.lerp(a, b, part)

@Composable
private fun Again(craze: Recap.Craze, moment: Moment) = RecapColumn {
    val cards = min(craze.times, 8)
    BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
        val side = min(maxWidth.value * 0.62f, maxHeight.value * 0.62f).dp
        repeat(cards) { i ->
            val from = 0.3f + i * 1.7f / cards
            val step = i - (cards - 1) / 2f
            CoverBox(craze.song.coverArt, Modifier.size(side).graphicsLayer {
                val part = moment.at(from, 0.45f)
                alpha = if (part > 0) 1f else 0f
                translationX = step * size.width * 0.075f
                translationY = -step * size.height * 0.055f - (1 - part) * size.height * 1.6f
                rotationZ = (1 - part) * 14 + sin(moment.now * 1.3f + i * 0.5f) * 1.2f * moment.at(2.4f, 1f)
                shadowElevation = 10.dp.toPx() * part
                shape = STACK
                clip = true
            }, STACK, large = true)
        }
    }
    Counting(craze.times.toLong(), moment, 0.3f, 1.9f, 76, Color.White) { "$it times" }
    Text(
        strong("in a single day. On ${craze.on.format(DAY)} you could not let go of ", craze.song.title, "."),
        Modifier.padding(top = 10.dp).rise(moment, 1.6f), style = NOTE, color = Color.White, maxLines = 4, overflow = TextOverflow.Ellipsis,
    )
}

private val STACK = RoundedCornerShape(16.dp)

@Composable
private fun Months(months: List<Song?>, moment: Moment) = RecapColumn {
    val ink = Color(0xFF18181B)
    Huge("Your year,\nmonth by month", 34, ink, Modifier.padding(top = 8.dp, bottom = 16.dp).rise(moment, 0.2f), lines = 2)
    (0..11).chunked(3).forEach { row ->
        Row(Modifier.weight(1f).padding(bottom = 10.dp), Arrangement.spacedBy(10.dp)) {
            row.forEach { i -> OfMonth(i, months.getOrNull(i), moment, ink) }
        }
    }
}

@Composable
private fun RowScope.OfMonth(i: Int, song: Song?, moment: Moment, ink: Color) = Column(Modifier.weight(1f)) {
    val far = 14 * LocalDensity.current.density
    Box(
        Modifier.weight(1f).fillMaxWidth().graphicsLayer {
            val part = moment.jump(0.4f + i * 0.13f, 0.7f)
            rotationY = (1 - part) * -100
            alpha = if (part > 0.1f) 1f else 0f
            cameraDistance = far
        }.clip(RoundedCornerShape(12.dp)).background(Color(0xFFE2E2E6)), contentAlignment = Alignment.Center,
    ) {
        if (song != null) CoverBox(song.coverArt, Modifier.fillMaxSize(), RectangleShape, large = true)
        else Text(if (i == 11) "Now playing" else "–", style = Type.label, color = Color(0xFF77777F))
    }
    Line(
        Month.of(i + 1).getDisplayName(NameStyle.SHORT, Locale.ENGLISH) + (song?.let { " · ${it.title}" } ?: ""),
        Type.label, ink, Modifier.padding(top = 4.dp).graphicsLayer { alpha = moment.at(0.6f + i * 0.13f) },
    )
}

@Composable
private fun Share(graph: Graph, recap: Recap, moment: Moment) = RecapColumn {
    val actions = LocalActions.current
    val context = LocalContext.current
    val layer = rememberGraphicsLayer()
    val lists by graph.library.playlists.collectAsState()
    val name = "Your ${recap.year}"
    var busy by remember { mutableStateOf(false) }
    val saved = lists.data?.any { it.name == name } == true
    Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
        Box(
            Modifier.graphicsLayer {
                val part = moment.jump(0.2f, 0.9f)
                translationY = (1 - part) * size.height
                rotationZ = (1 - part) * 16
                rotationY = sin(moment.now * 0.9f) * 5 * moment.at(1f, 1f) * (1 - moment.at(5f, 2.5f))
                cameraDistance = 14 * density
            }.clip(RoundedCornerShape(22.dp)).drawWithContent {
                layer.record { this@drawWithContent.drawContent() }
                drawLayer(layer)
            },
        ) { Poster(recap) }
    }
    Row(Modifier.padding(top = 16.dp).rise(moment, 0.9f), Arrangement.spacedBy(10.dp)) {
        PageButton("Share", Color(0xFFF5F5F7), Color(0xFF18181B)) {
            actions.attempt { share(context, layer.toImageBitmap().asAndroidBitmap(), name) }
        }
        if (recap.playlist.isNotEmpty()) PageButton(if (saved) "Playlist saved" else if (busy) "Saving…" else "Save playlist", Color(0xFF2C2C32), Color.White, !saved && !busy) {
            busy = true
            actions.attempt {
                try {
                    graph.library.createPlaylist(name, recap.playlist)
                } finally {
                    busy = false
                }
            }
        }
    }
}

@Composable
private fun RowScope.PageButton(text: String, back: Color, ink: Color, enabled: Boolean = true, onClick: () -> Unit) = Box(
    Modifier.weight(1f).height(50.dp).clip(RoundedCornerShape(14.dp)).background(back).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
    contentAlignment = Alignment.Center,
) { Text(text, style = Type.button, color = ink) }

/** The picture to share, with everything in it. */
@Composable
private fun Poster(recap: Recap) = Column(Modifier.background(Pink)) {
    val all = remember(recap) { recap.covers() }
    val covers = all.take(if (all.size >= 8) 8 else 4)
    if (covers.size >= 4) covers.chunked(4).forEach { row ->
        Row { row.forEach { CoverBox(it, Modifier.weight(1f).aspectRatio(1f), RectangleShape, large = true) } }
    }
    Column(Modifier.padding(18.dp)) {
        Text("${recap.year}", style = HUGE.copy(fontSize = 60.sp), color = Color.White)
        Row(Modifier.padding(top = 10.dp), Arrangement.spacedBy(12.dp)) {
            Names("Top artists", recap.artists)
            Names("Top songs", recap.songs.map { it.song.title })
        }
        Row(Modifier.fillMaxWidth().padding(top = 14.dp), Arrangement.SpaceBetween) {
            Text(count(recap.minutes.toInt(), "minute"), style = Type.button, color = DEEP)
            Text("Bloom", style = Type.button, color = DEEP)
        }
    }
}

@Composable
private fun RowScope.Names(title: String, names: List<String>) = Column(Modifier.weight(1f)) {
    Text(title, style = Type.button, color = DEEP)
    names.forEach { Line(it, Type.small, DEEP, Modifier.padding(top = 2.dp)) }
}

private suspend fun share(context: Context, picture: Bitmap, name: String) {
    val uri = withContext(Dispatchers.IO) {
        val file = context.cacheDir.resolve("shared").apply { mkdirs() }.resolve("${name.lowercase().replace(' ', '-')}.png")
        file.outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
        FileProvider.getUriForFile(context, "${context.packageName}.shared", file)
    }
    val send = Intent(Intent.ACTION_SEND).setType("image/png").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    send.clipData = ClipData.newRawUri(name, uri)
    context.startActivity(Intent.createChooser(send, name))
}
