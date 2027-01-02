package loom.core

import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sqrt

/** What everything is drawn on in each theme. Colours are opaque ARGB. */
enum class Ground(
    val page: Int, val surface: Int, val raised: Int, val muted: Int,
    /** The accent while no cover gives one. */
    val green: Int,
    private val rowShare: Double,
) {
    Dark(0xFF0D0D0F.toInt(), 0xFF17171A.toInt(), 0xFF242429.toInt(), 0xFFA8A8B1.toInt(), 0xFF8BD14A.toInt(), 0.15),
    Light(0xFFF7F6F3.toInt(), 0xFFFFFFFF.toInt(), 0xFFFFFFFF.toInt(), 0xFF5F5F66.toInt(), 0xFF407111.toInt(), 0.12);

    val surfaces get() = listOf(page, surface, raised)

    /** Behind the song that plays, whose title has the [accent]. */
    fun rowOf(accent: Int, under: Int = page) = blend(under, accent, rowShare)
}

fun opaque(red: Int, green: Int, blue: Int) = 0xFF shl 24 or (red shl 16) or (green shl 8) or blue

private val Int.red get() = this shr 16 and 255
private val Int.green get() = this shr 8 and 255
private val Int.blue get() = this and 255
private val Int.parts get() = listOf(red, green, blue)

private fun blend(under: Int, over: Int, share: Double): Int {
    val (red, green, blue) = under.parts.zip(over.parts) { a, b -> (a + (b - a) * share).roundToInt() }
    return opaque(red, green, blue)
}

private fun light(color: Int): Double {
    val (red, green, blue) = color.parts.map { part ->
        val value = part / 255.0
        if (value <= 0.03928) value / 12.92 else ((value + 0.055) / 1.055).pow(2.4)
    }
    return 0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/** From 1 to 21, as WCAG measures it. */
fun contrast(one: Int, other: Int): Double {
    val (dark, bright) = listOf(light(one), light(other)).sorted()
    return (bright + 0.05) / (dark + 0.05)
}

/** How far a colour is from grey, black and white. */
private fun vividness(color: Int) = (color.parts.max() - color.parts.min()) / 255.0

private fun distance(one: Int, other: Int) = one.parts.zip(other.parts) { a, b -> abs(a - b) }.sum()

private const val UNLIKE = 70

/** Three colours of a cover that are common, vivid and unlike each other. None for an empty picture. */
fun coverColors(pixels: IntArray): List<Int> {
    val ranked = pixels.groupBy { (it.red shr 5 shl 6) or (it.green shr 5 shl 3) or (it.blue shr 5) }
        // In order, so that a tie always gives the same colour.
        .toSortedMap().values
        .map { group ->
            val color = opaque(group.sumOf { it.red } / group.size, group.sumOf { it.green } / group.size, group.sumOf { it.blue } / group.size)
            color to group.size * (0.15 + vividness(color))
        }
        .sortedByDescending { it.second }.map { it.first }
    if (ranked.isEmpty()) return emptyList()
    val chosen = mutableListOf(ranked.first())
    for (color in ranked) if (chosen.size < 3 && chosen.all { distance(it, color) > UNLIKE }) chosen += color
    while (chosen.size < 3) chosen += chosen.first()
    return chosen
}

/** Below this a cover is told apart by its greys, and its accent would look like plain text. */
private const val LEAST_VIVID = 0.22
private const val LEAST_CONTRAST = 4.5
private const val STEP = 0.01

/** The most vivid of [colors], made lighter or darker until it can be read on [ground], and on its [page] if it is another. Null if none is vivid enough. */
fun accentOf(colors: List<Int>, ground: Ground, page: Int = ground.page): Int? {
    val vivid = colors.maxByOrNull(::vividness)?.takeIf { vividness(it) >= LEAST_VIVID } ?: return null
    val (hue, saturation, lightness) = hsl(vivid)
    val rich = saturation.coerceAtLeast(0.55)
    val tries = if (ground == Ground.Dark) generateSequence(lightness.coerceAtLeast(0.6)) { it + STEP }.takeWhile { it < 1 }
    else generateSequence(lightness.coerceAtMost(0.45)) { it - STEP }.takeWhile { it > 0 }
    return tries.map { fromHsl(hue, rich, it) }.firstOrNull { accent ->
        (ground.surfaces + page + ground.rowOf(accent, page)).all { contrast(accent, it) >= LEAST_CONTRAST }
    }
}

/** What an icon needs, which is less than text. With more, the accent would be almost black in the light theme. */
private const val LEAST_ICON_CONTRAST = 3.0

/** Where shuffle and repeat are in the player, in parts of the screen, and how wide it is for its height. */
private val MODES_ACROSS = listOf(0.1, 0.3, 0.5, 0.7, 0.9)
private val MODES_DOWN = listOf(0.72, 0.82, 0.92)
private val SHAPES = listOf(0.46, 1 / 0.46)
private val TURNS = List(24) { it / 24.0 }

/** For what is on in the player: the accent of the app, made lighter or darker if it could not be seen over the [colors] that drift there. */
fun modeAccentOf(colors: List<Int>, ground: Ground): Int {
    val accent = accentOf(colors, ground) ?: ground.green
    if (colors.isEmpty()) return accent
    val hardest = hardestBehindModes(colors, ground)
    val (hue, saturation, lightness) = hsl(accent)
    val step = if (ground == Ground.Dark) STEP else -STEP
    var light = lightness
    var seen = accent
    while (contrast(seen, hardest) < LEAST_ICON_CONTRAST) {
        light += step
        if (light <= 0 || light >= 1) break
        seen = fromHsl(hue, saturation, light)
    }
    return seen
}

/** The brightest colour in the dark theme and the darkest one in the light theme. */
private fun hardestBehindModes(colors: List<Int>, ground: Ground): Int {
    val all = SHAPES.flatMap { shape ->
        TURNS.flatMap { turn -> MODES_ACROSS.flatMap { x -> MODES_DOWN.map { y -> behind(x, y, turn, shape, colors, ground) } } }
    }
    return if (ground == Ground.Dark) all.maxBy(::light) else all.minBy(::light)
}

/** The background of the player at a place, in parts of the screen, as [Drift] draws it. */
internal fun behind(x: Double, y: Double, turn: Double, shape: Double, colors: List<Int>, ground: Ground): Int {
    val washed = blend(ground.page, colors[0], Drift.wash(ground))
    val lit = Drift.colors.fold(washed) { under, i ->
        val (middleX, middleY) = Drift.center(i, turn)
        val across = (x - middleX) * minOf(shape, 1.0)
        val down = (y - middleY) * minOf(1 / shape, 1.0)
        blend(under, colors[i], Drift.strength(i, ground) * Drift.rest(sqrt(across * across + down * down) / Drift.RADIUS))
    }
    return blend(lit, ground.page, Drift.veil(ground))
}

/** What the buttons over the colours of a cover are on, and what is [chosen] among them. */
data class Panel(val color: Int, val chosen: Int)

/** With the tone of the first of [colors], which is the most common one. Without a cover it is grey. */
fun panelOf(colors: List<Int>, ground: Ground): Panel {
    val tone = colors.firstOrNull() ?: GREY
    return when (ground) {
        Ground.Dark -> blend(ground.surface, tone, 0.18).let { Panel(it, blend(it, WHITE, 0.14)) }
        Ground.Light -> Panel(blend(ground.surface, tone, 0.07), blend(blend(ground.surface, tone, 0.18), BLACK, 0.08))
    }
}

/** What a cover of this [tone] lights the page with. Pale enough in each theme for small text to be read on it. */
fun glowOf(tone: Int, ground: Ground): Int = tinted(ground, tone, GLOWS) { contrast(ground.muted, it) >= LEAST_CONTRAST }

/** The whole page of an album, with the tone of the first of its [colors]. The accent there is the one of [accentOf] for this page. */
fun pageOf(colors: List<Int>, ground: Ground): Int = tinted(ground, colors.firstOrNull() ?: return ground.page, TINTS) { page ->
    val accent = accentOf(colors, ground, page) ?: ground.green
    contrast(ground.muted, page) >= LEAST_CONTRAST && contrast(accent, ground.rowOf(accent, page)) >= LEAST_CONTRAST
}

/** The page under the most of [tone], among some [shares] of it, that can be [read]. */
private fun tinted(ground: Ground, tone: Int, shares: List<Double>, read: (Int) -> Boolean): Int {
    val (hue, saturation, lightness) = hsl(tone)
    // A dark colour would only dirty a white page.
    val light = if (ground == Ground.Light) fromHsl(hue, saturation, lightness.coerceAtLeast(0.72)) else tone
    return shares.map { blend(ground.page, light, it) }.firstOrNull(read) ?: ground.page
}

private val GLOWS = (42 downTo 2 step 2).map { it / 100.0 }
private val TINTS = (20 downTo 1).map { it / 100.0 }

private const val WHITE = -1
private val BLACK = opaque(0, 0, 0)
private val GREY = opaque(128, 128, 128)

/** The hue from 0 to 6, and the rest from 0 to 1. */
private fun hsl(color: Int): Triple<Double, Double, Double> {
    val (red, green, blue) = color.parts.map { it / 255.0 }
    val most = maxOf(red, green, blue)
    val spread = most - minOf(red, green, blue)
    val lightness = most - spread / 2
    if (spread == 0.0) return Triple(0.0, 0.0, lightness)
    val hue = when (most) {
        red -> ((green - blue) / spread).mod(6.0)
        green -> (blue - red) / spread + 2
        else -> (red - green) / spread + 4
    }
    return Triple(hue, spread / (1 - abs(2 * lightness - 1)), lightness)
}

private fun fromHsl(hue: Double, saturation: Double, lightness: Double): Int {
    val spread = saturation * (1 - abs(2 * lightness - 1))
    fun part(shift: Int): Int {
        val away = abs((hue + shift).mod(6.0) - 3) - 1
        return ((lightness + spread * (away.coerceIn(0.0, 1.0) - 0.5)) * 255).roundToInt()
    }
    return opaque(part(0), part(4), part(2))
}
