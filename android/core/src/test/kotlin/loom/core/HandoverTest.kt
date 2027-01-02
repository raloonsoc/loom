package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class HandoverTest {
    private val songs = listOf("a", "b", "c").map { Song(it) }

    private fun left(by: String? = "loom") = ServerQueue("b", 65_400, "2027-01-15T08:00:01Z", by, songs)

    @Test fun saysWhereItComesFrom() {
        val names = mapOf(
            "loom-android" to "Loom on Android", "loom-ios" to "Loom on iPhone", "loom" to "Loom on your computer",
            "Loom" to "Loom on your computer", "feishin" to "Feishin", "NavidromeUI" to "NavidromeUI", null to "another app",
        )
        assertEquals(names, names.mapValues { (app) -> left(app).origin })
    }

    /** The desktop saves again under its name what it finds on opening. */
    @Test fun knowsWhenItIsAlreadyHere() {
        val here = PlayQueue.of(songs, 1)
        assertTrue(left().sameAs(here, 65_400))
        assertTrue(left().sameAs(here, 65_000))
        assertFalse(left().sameAs(here, 70_000))
        assertFalse(left().sameAs(PlayQueue.of(songs, 2), 65_400))
        assertFalse(left().sameAs(PlayQueue.of(songs.dropLast(1), 1), 65_400))
        assertFalse(left().sameAs(PlayQueue(), 0))
    }

    @Test fun aStationInTheQueueIsNotADifference() {
        val station = Song("station:1", stream = "https://a.example/jazz")
        assertTrue(left().sameAs(PlayQueue.of(listOf(station) + songs, 2), 65_400))
    }
}
