package bloom.core

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class JoinTest {
    private val join = Join(100.0, 20.0, 15.0, 30.0, 1.5, 0.02, 0.5, 0.8)

    /** How loud the piece itself is next to the song it comes from. */
    private fun piece(at: Double, gain: Double) = Math.pow(gain, (at / join.glide).coerceIn(0.0, 1.0))

    @Test fun nothingJumps() {
        for ((a, b) in listOf(0.3f to 0.45f, 1f to 1f, 0.9f to 0.2f)) {
            val levels = join.levels(a, b)
            assertEquals(a, levels.first(0.0), 0.001f)
            assertEquals(b, levels.second(60.0), 0.001f)
            assertEquals(levels.first(join.leave), levels.inside(0.0), 0.001f)
            assertEquals(levels.second(join.enter), levels.inside(join.length), 0.001f)
            for (at in 0..300) assertTrue(levels.inside(at / 10.0) <= 1f)
            // The first song keeps sounding the same while the piece changes underneath.
            for (at in listOf(0.0, 0.5, 1.0, 1.5)) assertTrue(abs(levels.inside(at) * piece(at, join.gainA) - levels.first(join.leave)) < 0.001)
        }
    }

    @Test fun onlyLoudSongsNeedToBeEased() {
        assertEquals(0.0, join.levels(0.3f, 0.45f).ahead)
        assertEquals(10.0, join.levels(1f, 1f).ahead)
    }
}
