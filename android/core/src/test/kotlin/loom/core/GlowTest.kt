package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

class GlowTest {
    @Test
    fun `the date can be read over the glow of any cover`() {
        val steps = listOf(0, 51, 102, 153, 204, 255)
        for (ground in Ground.entries) for (r in steps) for (g in steps) for (b in steps) {
            assertTrue(contrast(ground.muted, glowOf(opaque(r, g, b), ground)) >= 4.5, "$ground, $r $g $b")
        }
    }

    @Test
    fun `the glow has the colour of the cover`() {
        for (ground in Ground.entries) {
            val red = glowOf(0xFFE02020.toInt(), ground)
            assertNotEquals(ground.page, red)
            assertTrue((red shr 16 and 255) > (red and 255) + 25, "$ground")
        }
    }

    @Test
    fun `a cover like the page does not glow`() {
        for (ground in Ground.entries) assertEquals(ground.page, glowOf(ground.page, ground))
    }
}
