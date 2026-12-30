package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue

class PanelTest {
    private val text = mapOf(Ground.Dark to 0xFFF5F5F7.toInt(), Ground.Light to 0xFF18181B.toInt())
    private val heart = mapOf(Ground.Dark to 0xFFFF4B5F.toInt(), Ground.Light to 0xFFE0243C.toInt())

    @Test
    fun `text and hearts can be seen on the panel of any cover`() {
        val steps = listOf(0, 51, 102, 153, 204, 255)
        for (ground in Ground.entries) for (r in steps) for (g in steps) for (b in steps) {
            val panel = panelOf(listOf(opaque(r, g, b)), ground)
            assertTrue(contrast(text.getValue(ground), panel.color) >= 7, "text, $ground, $r $g $b")
            assertTrue(contrast(text.getValue(ground), panel.chosen) >= 4.5, "chosen, $ground, $r $g $b")
            assertTrue(contrast(heart.getValue(ground), panel.color) >= 3, "heart, $ground, $r $g $b")
        }
    }

    @Test
    fun `the panel has the tone of the most common colour`() {
        val red = 0xFFE02020.toInt()
        val blue = 0xFF2020E0.toInt()
        for (ground in Ground.entries) {
            assertEquals(panelOf(listOf(red), ground), panelOf(listOf(red, blue), ground))
            assertNotEquals(panelOf(listOf(red), ground), panelOf(listOf(blue), ground))
            val color = panelOf(listOf(red), ground).color
            assertTrue((color shr 16 and 255) > (color and 255), "$ground")
        }
    }

    @Test
    fun `what is chosen stands out of the panel, also without a cover`() {
        for (ground in Ground.entries) for (colors in listOf(emptyList(), listOf(0xFF000000.toInt()), listOf(0xFFFFFFFF.toInt()))) {
            val panel = panelOf(colors, ground)
            assertTrue(contrast(panel.color, panel.chosen) >= 1.15, "$ground $colors")
        }
    }
}
