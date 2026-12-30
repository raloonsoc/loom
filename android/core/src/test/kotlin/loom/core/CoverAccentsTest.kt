package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** The iPhone app checks the same file, so a cover gives the same accent on both. */
class CoverAccentsTest {
    @Serializable
    private class Case(val pixels: Map<String, Int>, val colors: List<String>, val dark: String?, val light: String?)

    private val String.color get() = 0xFF shl 24 or toInt(16)
    private val Int.hex get() = "%06X".format(this and 0xFFFFFF)

    @Test
    fun `each cover gives the accent that is written down`() {
        val text = checkNotNull(javaClass.getResource("/cover-accents.json")).readText()
        val cases = Json.decodeFromString<List<Case>>(text)
        assertTrue(cases.isNotEmpty())
        for (case in cases) {
            val colors = coverColors(case.pixels.flatMap { (hex, count) -> List(count) { hex.color } }.toIntArray())
            assertEquals(case.colors, colors.map { it.hex }, "${case.pixels}")
            assertEquals(case.dark, accentOf(colors, Ground.Dark)?.hex, "${case.pixels}")
            assertEquals(case.light, accentOf(colors, Ground.Light)?.hex, "${case.pixels}")
        }
    }
}
