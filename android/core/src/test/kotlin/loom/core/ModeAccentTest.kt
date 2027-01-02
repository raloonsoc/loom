package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ModeAccentTest {
    private val steps = listOf(0, 51, 102, 153, 204, 255)
    private val covers = steps.flatMap { r -> steps.flatMap { g -> steps.map { b -> List(3) { opaque(r, g, b) } } } } + listOf(
        listOf(0xFFF38F49.toInt(), 0xFF30303A.toInt(), 0xFFB0A8A0.toInt()),
        listOf(0xFFFFFFFF.toInt(), 0xFFE02020.toInt(), 0xFF000000.toInt()),
        listOf(0xFF000000.toInt(), 0xFF2040E0.toInt(), 0xFFFFFF00.toInt()),
    )

    @Test
    fun `shuffle and repeat can be seen behind any cover while its colours drift`() {
        for (ground in Ground.entries) for (colors in covers) {
            val accent = modeAccentOf(colors, ground)
            for (shape in listOf(0.46, 1 / 0.46)) for (x in listOf(0.1, 0.9)) for (turn in 0 until 10) {
                val under = behind(x, 0.82, turn / 10.0, shape, colors, ground)
                assertTrue(contrast(accent, under) >= 2.95, "$ground $colors")
            }
        }
    }

    @Test
    fun `the accent of the app is kept where it can be seen`() {
        val colors = listOf(0xFF203060.toInt(), 0xFF603020.toInt(), 0xFF203060.toInt())
        assertEquals(accentOf(colors, Ground.Dark), modeAccentOf(colors, Ground.Dark))
    }

    @Test
    fun `without a cover it is the green of Loom`() {
        for (ground in Ground.entries) assertEquals(ground.green, modeAccentOf(emptyList(), ground))
    }
}
