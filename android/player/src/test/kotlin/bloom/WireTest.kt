package bloom

import bloom.core.PlayQueue
import bloom.core.Song
import bloom.playback.SavedQueue
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class WireTest {
    private fun songs(count: Int, noise: Int = 0) = List(count) { i ->
        Song("s$i", title = "Song $i" + String(CharArray(noise) { Random.nextInt(33, 120).toChar() }), duration = 200)
    }

    @Test
    fun `a short queue arrives whole`() {
        val saved = SavedQueue(PlayQueue.of(songs(200), 50, "Gym").shuffle { it.indices.toList().reversed() }, 1234)
        assertEquals(Handed(saved, true), Wire.unpack(Wire.packQueue(saved, true)))
    }

    @Test
    fun `a long queue fits and stays on the same song`() {
        val saved = SavedQueue(PlayQueue.of(songs(5000, noise = 200), 3000, "All"), 5)
        val bytes = Wire.packQueue(saved, false)
        assertTrue(bytes.size <= 100_000)
        val got = Wire.unpack<Handed>(bytes).saved
        assertEquals(saved.queue.current, got.queue.current)
        assertTrue(got.queue.upcoming.size > 100)
    }
}
