package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals

class MarqueeTest {
    // 240 and the gap take 10 seconds, after waiting for 2.
    private fun at(vararg ms: Long) = ms.map { Marquee.offset(it, 240f) }

    @Test
    fun `it waits and then slides at an even pace`() = assertEquals(listOf(0f, 0f, 28f, 140f), at(0, 2000, 3000, 7000))

    @Test
    fun `it starts over when its copy reaches the place where it began`() = assertEquals(listOf(277.2f, 0f, 0f, 28f), at(11_900, 12_000, 14_000, 15_000))
}
