package loom.core

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The page of an album, that has the tone of its cover. */
class TintTest {
    private val steps = (0..255 step 51)
    private val tones = steps.flatMap { r -> steps.flatMap { g -> steps.map { b -> opaque(r, g, b) } } }

    @Test fun everythingCanBeReadOnIt() {
        for (ground in Ground.entries) for (tone in tones) for (other in listOf(tone, opaque(255, 230, 0), opaque(40, 60, 200))) {
            val colors = listOf(tone, other, tone)
            val page = pageOf(colors, ground)
            val accent = accentOf(colors, ground, page) ?: ground.green
            val name = "$ground ${tone.toUInt().toString(16)} ${other.toUInt().toString(16)}"
            assertTrue(contrast(ground.muted, page) >= 4.5, name)
            assertTrue(contrast(accent, ground.rowOf(accent, page)) >= 4.5, name)
        }
    }

    @Test fun aVividCoverIsSeenInIt() {
        for (ground in Ground.entries) for (tone in listOf(opaque(232, 74, 27), opaque(40, 60, 200), opaque(20, 160, 90)))
            assertTrue(far(ground.page, pageOf(listOf(tone, tone, tone), ground)) >= 20, "$ground ${tone.toUInt().toString(16)}")
    }

    private fun far(one: Int, other: Int) = listOf(16, 8, 0).sumOf { abs((one shr it and 255) - (other shr it and 255)) }

    @Test fun withoutACoverItIsThePlainOne() = Ground.entries.forEach { assertEquals(it.page, pageOf(emptyList(), it)) }
}
