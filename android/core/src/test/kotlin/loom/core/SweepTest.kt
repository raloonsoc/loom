package loom.core

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class SweepTest {
    // "Me tiene envuelto" with a pause before the last word.
    private val line = LyricLine(
        "Me tiene envuelto", 1000,
        listOf(LyricWord(0, 2, 1000, 1200), LyricWord(3, 8, 1200, 2000), LyricWord(9, 17, 2600, 3000)),
    )
    private val sweep = Sweep(line, FloatArray(17) { if (it % 3 == 0) 4f else 12f })

    @Test
    fun `every word starts on time and the pause is kept`() {
        listOf(1000.0 to 0f, 1200.0 to 3f, 2000.0 to 8f, 2600.0 to 9f, 3000.0 to 17f).forEach { (ms, chars) ->
            assertEquals(chars, sweep.at(ms), 0.01f)
        }
    }

    @Test
    fun `it never goes back nor jumps`() {
        var last = 0f
        for (ms in 900..3100) {
            val now = sweep.at(ms.toDouble())
            assertTrue(now >= last - 0.001f && now - last < 0.2f, "$ms: $last to $now")
            last = now
        }
    }

    @Test
    fun `words at the same moment do not break it`() {
        val odd = Sweep(LyricLine("a b c", 0, listOf(LyricWord(0, 1, 100, 100), LyricWord(2, 3, 100, 100), LyricWord(4, 5, 100, 100))), FloatArray(5) { 1f })
        assertEquals(0f, odd.at(50.0))
        assertEquals(5f, odd.at(200.0))
        assertEquals(0f, Sweep(LyricLine("a"), FloatArray(0)).at(10.0))
    }

    @Test
    fun `the clock is even although the player is not`() {
        val clock = SmoothClock()
        var last = 0.0
        for (i in 1..600) {
            val real = i * 8.333
            // It answers every 250 ms, and not always equally late.
            val turn = (real / 250).toLong()
            val said = turn * 250 - if (turn % 3 == 0L) 12 else 0
            val now = clock.at((real * 1e6).toLong(), maxOf(said, 0))
            if (i > 1) assertTrue(abs(now - last - 8.333) < 1.0, "step ${now - last}")
            assertTrue(abs(now - real) < 40)
            last = now
        }
        assertEquals(90_000.0, clock.at((601 * 8.333 * 1e6).toLong(), 90_000))
    }

    @Test
    fun `the last word is finished before the next line comes`() {
        val lyrics = Lyrics(listOf(line, LyricLine("Otra", 3000), LyricLine("Y otra", 5000)), true)
        assertEquals(listOf(0, 0, 1, 1, 2), listOf(2000L, 2900L, 3000L, 4800L, 4900L).map(lyrics::lineShownAt))
    }

    @Test
    fun `the other lines stay behind like on the desktop`() {
        assertEquals(listOf(0.14f, 0.2f, 1f, 0.2f, 0.14f, 0.1f), (0 until 6).map { Lyrics.strength(it, 2) })
        assertEquals(0.45f, Lyrics.strength(0, -1))
    }
}
