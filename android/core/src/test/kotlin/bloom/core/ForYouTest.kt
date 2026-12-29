package bloom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ForYouTest {
    private val day = 86_400_000L
    private val now = 400 * day
    private fun song(id: String, artist: String, title: String = "Song $id") = Song(id, title, artist.substringBefore(","), displayArtist = artist, duration = 200)

    /** Two groups of artists that sing together, and one apart. */
    private val songs = (1..40).map { song("a$it", if (it % 4 == 0) "Ana, Bea" else if (it % 2 == 0) "Bea" else "Ana") } +
        (1..40).map { song("c$it", if (it % 4 == 0) "Cid, Dan" else if (it % 2 == 0) "Dan" else "Cid") } + (1..40).map { song("e$it", "Eva") }

    private fun heard(id: String, daysAgo: Int, seconds: Int = 200, came: Came = Came.Next, left: Left = Left.Finished, again: Int = 0) =
        Heard(id, "", songs.find { it.id == id }?.artist, now - daysAgo * day, seconds * 1000L, 200_000, came, left, again)

    private fun taste(history: List<Heard> = emptyList(), starred: Set<String> = emptySet(), hidden: Set<String> = emptySet()) = Taste(history, songs, starred, hidden, now)

    @Test fun whatSomeoneDoesSaysHowMuchTheyLikeIt() {
        val taste = taste()
        val order = listOf(
            heard("a1", 1, 3, left = Left.Skipped), heard("a1", 1, 60, left = Left.Skipped), heard("a1", 1, 60, left = Left.Changed), heard("a1", 1, 120, left = Left.Skipped),
            heard("a1", 1), heard("a1", 1, came = Came.Chosen), heard("a1", 1, came = Came.Back), heard("a1", 1, came = Came.Back, again = 2),
        ).map(taste::value)
        assertEquals(order.sorted(), order)
        assertTrue(order[0] < -0.9 && order[2] == 0.0)
        // Taking off a song that was chosen by mistake does not count in its favour.
        assertTrue(taste.value(heard("a1", 1, 3, came = Came.Chosen, left = Left.Skipped)) < -0.9)
    }

    @Test fun mixesKeepTogetherWhoGoesTogether() {
        val mixes = taste(listOf(heard("a1", 2), heard("c1", 1))).mixes(7, mapOf("ana" to "pic-ana"), size = 30)
        assertTrue(mixes.size >= 2)
        val all = mixes.flatMap { it.songs }.map { it.id }
        assertEquals(all.size, all.toSet().size)
        val ana = mixes.first { it.note.startsWith("Ana") || it.note.startsWith("Bea") }
        assertTrue(ana.note.contains("Ana") && ana.note.contains("Bea"), ana.note)
        assertEquals("pic-ana", ana.cover)
        assertEquals(listOf("Mix 1", "Mix 2"), mixes.map { it.name }.take(2))
    }

    @Test fun mixesChangeWithTheDayAndNotWithinIt() {
        val taste = taste()
        fun ids(seed: Long) = taste.mixes(seed, emptyMap(), size = 20).map { mix -> mix.songs.map { it.id } }
        assertEquals(ids(1), ids(1))
        assertTrue(ids(1) != ids(2))
        assertEquals(emptyList(), Taste(emptyList(), emptyList(), emptySet(), emptySet(), now).mixes(1, emptyMap()))
    }

    @Test fun likedSongsComeUpMoreAndTheRejectedOnesDoNot() {
        val liked = (1..5).flatMap { n -> (3..8).map { heard("e$n", it, came = Came.Chosen) } }
        val rejected = (6..10).flatMap { n -> (3..5).map { heard("e$n", it, 4, left = Left.Skipped) } }
        val taste = taste(liked + rejected, hidden = setOf("e11"))
        val times = (1L..40L).flatMap { seed -> taste.mixes(seed, emptyMap(), size = 20).flatMap { it.songs } }.groupingBy { it.id }.eachCount()
        val good = (1..5).sumOf { times["e$it"] ?: 0 } / 5.0
        val usual = (20..40).sumOf { times["e$it"] ?: 0 } / 21.0
        assertTrue(good > usual * 1.5, "$good / $usual")
        assertTrue((6..11).all { "e$it" !in times })
    }

    @Test fun onRepeatNeedsMoreThanOneListen() {
        val taste = taste(listOf(heard("a1", 1), heard("a1", 2), heard("a2", 1), heard("c1", 3, again = 1), heard("e1", 40), heard("e1", 41)))
        assertEquals(listOf("a1", "c1"), taste.onRepeat().map { it.id })
        assertTrue(taste(listOf(heard("a1", 1), heard("a1", 2)), hidden = setOf("a1")).onRepeat().isEmpty())
    }

    @Test fun forgottenWereLikedLongAgo() {
        val old = listOf(100, 101, 102).map { heard("a1", it) } + listOf(100, 101, 102, 3).map { heard("a2", it) } + heard("a3", 100)
        val taste = taste(old, starred = setOf("c1", "c2"))
        val found = taste.forgotten(1, { if (it.id == "c1") now - 90 * day else now - day }).map { it.id }
        assertEquals(setOf("a1", "c1"), found.toSet())
    }

    @Test fun hidingSeveralSongsOfAnArtistCountsAgainstThem() {
        assertTrue(taste(hidden = setOf("e1", "e2", "e3", "e4")).likesArtist("EVA") < taste(hidden = setOf("e1", "e2")).likesArtist("Eva") / 2)
    }
}
