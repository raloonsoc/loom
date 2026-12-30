package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class CoverColorsTest {
    private fun cover(vararg parts: Pair<Int, Int>) = parts.flatMap { (color, count) -> List(count) { color } }.toIntArray()

    @Test
    fun `the colours are common, vivid and unlike each other`() {
        val pixels = cover(0xFF101010.toInt() to 200, 0xFFE02020.toInt() to 150, 0xFFE42424.toInt() to 100, 0xFF2040E0.toInt() to 100)
        assertEquals(listOf(0xFFE12121.toInt(), 0xFF2040E0.toInt(), 0xFF101010.toInt()), coverColors(pixels))
    }

    @Test
    fun `a cover of one colour gives it three times`() {
        assertEquals(List(3) { 0xFF3080C0.toInt() }, coverColors(cover(0xFF3080C0.toInt() to 50)))
    }

    @Test
    fun `the order of the pixels does not matter, not even in a tie`() {
        val pixels = cover(0xFFE02020.toInt() to 100, 0xFF20E020.toInt() to 100, 0xFF2020E0.toInt() to 100, 0xFFE0E020.toInt() to 100)
        assertEquals(coverColors(pixels), coverColors(pixels.reversedArray()))
    }

    @Test
    fun `an empty picture has no colours`() {
        assertEquals(emptyList(), coverColors(IntArray(0)))
        assertNull(accentOf(emptyList(), Ground.Dark))
    }

    @Test
    fun `any accent can be read where it is written`() {
        val steps = listOf(0, 51, 102, 153, 204, 255)
        for (ground in Ground.entries) for (r in steps) for (g in steps) for (b in steps) {
            val accent = accentOf(listOf(opaque(r, g, b)), ground) ?: continue
            for (surface in ground.surfaces + ground.rowOf(accent)) {
                assertTrue(contrast(accent, surface) >= 4.5, "$ground, $r $g $b gives ${accent.toUInt().toString(16)}")
            }
        }
    }

    @Test
    fun `the green of Loom can be read where it is written`() {
        for (ground in Ground.entries) for (surface in ground.surfaces + ground.rowOf(ground.green)) {
            assertTrue(contrast(ground.green, surface) >= 4.5, "$ground on ${surface.toUInt().toString(16)}")
        }
    }

    @Test
    fun `the accent keeps the hue of the most vivid colour`() {
        val orange = accentOf(listOf(0xFF30303A.toInt(), 0xFFF38F49.toInt(), 0xFFB0A8A0.toInt()), Ground.Dark)!!
        assertTrue((orange shr 16 and 255) > (orange shr 8 and 255) && (orange shr 8 and 255) > (orange and 255))
        assertNotEquals(orange, accentOf(listOf(0xFFF38F49.toInt()), Ground.Light))
    }

    @Test
    fun `a cover without a colour of its own has no accent`() {
        for (ground in Ground.entries) for (grey in listOf(0xFF000000, 0xFFFFFFFF, 0xFF808080, 0xFF73724A)) {
            assertNull(accentOf(listOf(grey.toInt()), ground))
        }
    }
}
