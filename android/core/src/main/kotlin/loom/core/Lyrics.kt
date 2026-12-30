package loom.core

import kotlin.math.abs
import kotlin.math.exp
import kotlinx.serialization.Serializable

/** When a piece of a line is sung. [from] and [to] are places in its text, [to] excluded. */
@Serializable
data class LyricWord(val from: Int, val to: Int, val startMs: Long, val endMs: Long? = null)

@Serializable
data class LyricLine(val text: String, val startMs: Long? = null, val words: List<LyricWord> = emptyList()) {
    /** When the last word ends, if the words say it. */
    internal val endMs get() = words.lastOrNull()?.endMs
}

/**
 * How far the voice is in a line at each moment. It goes through the start of every word on time, but
 * its speed changes little by little. [widths] is how much each character takes on screen.
 */
class Sweep(line: LyricLine, widths: FloatArray) {
    private val upTo = FloatArray(line.text.length + 1).also { for (i in line.text.indices) it[i + 1] = it[i] + (widths.getOrNull(i) ?: 0f).coerceAtLeast(0.01f) }
    private val times: DoubleArray
    private val places: DoubleArray
    private val slopes: DoubleArray

    init {
        val points = ArrayList<Pair<Double, Double>>()
        fun add(ms: Long, char: Int) {
            val time = ms.toDouble()
            // Two words at the same moment: the later one counts.
            if (points.isNotEmpty() && time <= points.last().first) points.removeAt(points.lastIndex)
            points.add(time to upTo[char.coerceIn(0, line.text.length)].toDouble())
        }
        line.words.forEachIndexed { i, word ->
            add(word.startMs, word.from)
            val next = line.words.getOrNull(i + 1)
            val end = word.endMs ?: next?.startMs ?: (word.startMs + LAST_WORD)
            // The voice rests between words only if there is a pause to notice.
            if (next == null) add(maxOf(end, word.startMs + 1), line.text.length)
            else if (next.startMs - end > PAUSE && end > word.startMs) add(end, word.to)
        }
        times = DoubleArray(points.size) { points[it].first }
        places = DoubleArray(points.size) { points[it].second }
        // A curve that never goes back (Fritsch and Carlson).
        val speeds = DoubleArray((points.size - 1).coerceAtLeast(0)) { (places[it + 1] - places[it]) / (times[it + 1] - times[it]) }
        slopes = DoubleArray(points.size) { i ->
            when {
                speeds.isEmpty() -> 0.0
                i == 0 -> speeds.first()
                i == points.lastIndex -> speeds.last()
                speeds[i - 1] <= 0 || speeds[i] <= 0 -> 0.0
                else -> {
                    val before = times[i] - times[i - 1]
                    val after = times[i + 1] - times[i]
                    val near = 2 * after + before
                    val far = after + 2 * before
                    (near + far) / (near / speeds[i - 1] + far / speeds[i])
                }
            }
        }
    }

    /** How many characters have been sung, with a fraction inside the current one. */
    fun at(positionMs: Double): Float {
        if (times.isEmpty() || positionMs <= times.first()) return 0f
        if (positionMs >= times.last()) return (upTo.size - 1).toFloat()
        var i = 0
        while (times[i + 1] <= positionMs) i++
        val length = times[i + 1] - times[i]
        val t = (positionMs - times[i]) / length
        val place = places[i] * (1 + 2 * t) * (1 - t) * (1 - t) + slopes[i] * length * t * (1 - t) * (1 - t) +
            places[i + 1] * t * t * (3 - 2 * t) + slopes[i + 1] * length * t * t * (t - 1)
        var char = upTo.binarySearch(place.toFloat())
        if (char < 0) char = -char - 2
        if (char >= upTo.size - 1) return (upTo.size - 1).toFloat()
        if (char < 0) return 0f
        return char + ((place - upTo[char]) / (upTo[char + 1] - upTo[char])).toFloat().coerceIn(0f, 1f)
    }

    private companion object {
        const val LAST_WORD = 500L
        const val PAUSE = 80L
    }
}

/**
 * To save battery the player only says where it is about four times a second, and stays still in between.
 * This keeps going at an even pace meanwhile, for things that move on every frame.
 */
class SmoothClock {
    private var frame = 0L
    private var now = Double.NaN
    private var said = -1L
    private var saidAt = 0L

    fun at(frameNanos: Long, playerMs: Long): Double {
        val passed = (frameNanos - frame) / 1e6
        frame = frameNanos
        if (playerMs != said) {
            said = playerMs
            saidAt = frameNanos
        }
        // Without news for a while the song has stopped, whatever the reason.
        val real = playerMs + ((frameNanos - saidAt) / 1e6).coerceAtMost(LONGEST)
        val expected = now + passed
        val off = real - expected
        // Also true the first time. A long way off is a jump in the song.
        now = if (off.isNaN() || passed !in 0.0..500.0 || abs(off) > JUMP) real else expected + off * (1 - exp(-passed / SETTLE))
        return now
    }

    private companion object {
        const val LONGEST = 1200.0
        const val JUMP = 150.0
        const val SETTLE = 400.0
    }
}

@Serializable
data class Lyrics(val lines: List<LyricLine> = emptyList(), val synced: Boolean = false) {
    val hasWords get() = lines.any { it.words.isNotEmpty() }
    val isEmpty get() = lines.all { it.text.isBlank() }

    /** Index of the line being sung, or -1 before the first one. */
    fun lineAt(positionMs: Long): Int {
        var low = 0
        var high = lines.size
        while (low < high) {
            val mid = (low + high) / 2
            if ((lines[mid].startMs ?: 0) <= positionMs) low = mid + 1 else high = mid
        }
        return low - 1
    }

    /** The line to show: the next one comes a little early, but not before the last word of this one ends. */
    fun lineShownAt(positionMs: Long): Int {
        val next = lineAt(positionMs + EARLY)
        val before = lines.getOrNull(next - 1)?.endMs ?: return next
        return if (positionMs < minOf(before, lines[next].startMs ?: 0)) next - 1 else next
    }

    companion object {
        private const val EARLY = 150L

        /** What has not been sung yet of a line that is being sung. */
        const val UNSUNG = 0.45f

        /** How strongly a line is seen while [shown] is sung, like on the desktop. */
        fun strength(line: Int, shown: Int): Float = when {
            shown < 0 -> UNSUNG
            line == shown -> 1f
            abs(line - shown) == 1 -> 0.2f
            abs(line - shown) == 2 -> 0.14f
            else -> 0.1f
        }

        /** Servers count the bytes of a line, with [last] included; here it is characters. Null when it does not fit. */
        internal fun word(line: String, first: Int, last: Int, startMs: Long, endMs: Long?): LyricWord? {
            var bytes = 0
            var from = -1
            var i = 0
            while (i < line.length) {
                if (bytes == first) from = i
                val code = line.codePointAt(i)
                bytes += if (code < 0x80) 1 else if (code < 0x800) 2 else if (code < 0x10000) 3 else 4
                i += Character.charCount(code)
                if (from >= 0 && bytes == last + 1) return LyricWord(from, i, startMs, endMs)
            }
            return null
        }

        private val stamp = Regex("""\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?]""")

        /** Reads LRC text, or plain text when it has no time marks. */
        fun parse(text: String): Lyrics {
            val timed = text.lineSequence().flatMap { line ->
                val marks = stamp.findAll(line).toList()
                val words = line.replace(stamp, "").trim()
                marks.asSequence().map { m ->
                    val (min, sec, frac) = m.destructured
                    LyricLine(words, (min.toLong() * 60 + sec.toLong()) * 1000 + frac.padEnd(3, '0').toLong())
                }
            }.sortedBy { it.startMs }.toList()
            if (timed.isNotEmpty()) return Lyrics(timed, synced = true)
            return Lyrics(text.trim().lines().map { LyricLine(it.trim()) })
        }
    }
}
