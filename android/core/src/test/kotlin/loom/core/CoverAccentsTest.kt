package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** The iPhone app checks the same file, so a cover gives the same accent on both. */
class CoverAccentsTest {
    @Serializable
    private class Case(val pixels: Map<String, Int>, val colors: List<String>, val dark: String?, val light: String?, val darkMode: String, val lightMode: String)

    private val String.color get() = 0xFF shl 24 or toInt(16)
    private val Int.hex get() = "%06X".format(this and 0xFFFFFF)

    private val cases = Json.decodeFromString<List<Case>>(checkNotNull(javaClass.getResource("/cover-accents.json")).readText())

    @Test
    fun `text can be read on the panels of each cover`() {
        for (case in cases) for ((ground, text) in listOf(Ground.Dark to "F5F5F7", Ground.Light to "18181B")) {
            val panel = panelOf(case.colors.map { it.color }, ground)
            assertTrue(contrast(text.color, panel.color) >= 7, "$ground ${case.pixels}")
            assertTrue(contrast(text.color, panel.chosen) >= 4.5, "$ground ${case.pixels}")
        }
    }

    @Test
    fun `each cover gives the accent that is written down`() {
        assertTrue(cases.isNotEmpty())
        for (case in cases) {
            val colors = coverColors(case.pixels.flatMap { (hex, count) -> List(count) { hex.color } }.toIntArray())
            assertEquals(case.colors, colors.map { it.hex }, "${case.pixels}")
            assertEquals(case.dark, accentOf(colors, Ground.Dark)?.hex, "${case.pixels}")
            assertEquals(case.light, accentOf(colors, Ground.Light)?.hex, "${case.pixels}")
            assertEquals(case.darkMode, modeAccentOf(colors, Ground.Dark).hex, "${case.pixels}")
            assertEquals(case.lightMode, modeAccentOf(colors, Ground.Light).hex, "${case.pixels}")
        }
    }
}
