package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class DriftTest {
    @Test
    fun `every colour travels a fifth of the screen each way`() {
        val rest = listOf(0.15 to 0.1, 0.85 to 0.25, 0.5 to 0.85)
        for (color in Drift.colors) {
            val places = (0 until 100).map { Drift.center(color, it / 100.0) }
            for ((middle, along) in listOf(rest[color].first to places.map { it.first }, rest[color].second to places.map { it.second })) {
                assertTrue(along.max() - middle >= 0.2, "colour $color: ${along.max() - middle}")
                assertTrue(middle - along.min() >= 0.2, "colour $color: ${middle - along.min()}")
            }
        }
    }

    @Test
    fun `a turn takes as long as on the desktop and starts over without a jump`() {
        assertEquals(30_000, Drift.PERIOD_MS)
        for (color in Drift.colors) {
            val (start, end) = Drift.center(color, 0.0) to Drift.center(color, 1.0)
            assertEquals(start.first, end.first, 1e-9)
            assertEquals(start.second, end.second, 1e-9)
        }
    }
}
