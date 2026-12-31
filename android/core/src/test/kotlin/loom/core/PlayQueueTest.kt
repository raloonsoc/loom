package loom.core

import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class PlayQueueTest {
    private fun songs(vararg ids: String) = ids.map { Song(it, it) }
    private fun PlayQueue.ids() = items.joinToString(" ") { it.song.id }
    private fun PlayQueue.now() = current?.song?.id
    private fun PlayQueue.uid(id: String) = items.first { it.song.id == id }.uid
    private val reverse = { list: List<Song> -> list.indices.reversed().toList() }
    private val album = PlayQueue.of(songs("P1", "P2", "P3"))
    private val mixed = album.addToQueue(songs("A")).addToQueue(songs("B")).playNext(songs("C"))

    @Test fun manualSongsPlayBeforeTheList() = assertEquals("P1 C A B P2 P3", mixed.ids())

    @Test fun addingWhileAManualSongPlays() {
        val queue = mixed.next(reverse)!!.next(reverse)!!.addToQueue(songs("D"))
        assertEquals("A", queue.now())
        assertEquals("P1 C A B D P2 P3", queue.ids())
    }

    @Test fun shuffleKeepsManualSongsNextAndComesBack() {
        val on = mixed.shuffle(reverse)
        assertEquals("P1 C A B P3 P2", on.ids())
        assertEquals("P1 C A B P2 P3", on.unshuffle().ids())
        val later = on.next(reverse)!!.next(reverse)!!
        assertEquals("P1 A B P2 P3", later.unshuffle().ids())
        assertEquals("A", later.unshuffle().now())
    }

    @Test fun shuffleIncludesEarlierSongs() {
        val queue = PlayQueue.of(songs("a", "b", "c", "d"), 2).shuffle(reverse)
        assertEquals("c d b a", queue.ids())
        val off = queue.next(reverse)!!.unshuffle()
        assertEquals("a b c d", off.ids())
        assertEquals("d", off.now())
    }

    @Test fun shuffleWhileAManualSongPlaysRemembersThePlace() {
        val queue = album.next(reverse)!!.addToQueue(songs("A")).next(reverse)!!.shuffle(reverse)
        assertEquals("A P3 P2 P1", queue.ids())
        assertEquals("P1 P2 A P3", queue.unshuffle().ids())
        assertEquals("A", queue.unshuffle().now())
    }

    @Test fun jumpingOverManualSongsKeepsThemNext() {
        val queue = mixed.jumpTo(mixed.uid("P3"))
        assertEquals("P1 P2 P3 C A B", queue.ids())
        assertEquals("P3", queue.now())
        val manual = mixed.jumpTo(mixed.uid("A"))
        assertEquals("A", manual.now())
        assertEquals(1, manual.pendingManual)
    }

    @Test fun previousPutsManualSongsFirstAgain() {
        val queue = album.next(reverse)!!.addToQueue(songs("A")).previous()!!
        assertEquals("P1 A P2 P3", queue.ids())
        assertNull(queue.previous())
    }

    @Test fun movingChangesGroup() {
        val up = mixed.move(mixed.uid("P3"), mixed.uid("A"))
        assertEquals("P1 C P3 A B P2", up.ids())
        assertEquals(4, up.pendingManual)
        val down = mixed.move(mixed.uid("C"), mixed.uid("P3"))
        assertEquals("P1 A B P2 P3 C", down.ids())
        assertEquals(2, down.pendingManual)
        val on = mixed.shuffle(reverse)
        assertEquals("P1 A B P2 P3 C", on.move(on.uid("C"), on.uid("P2")).unshuffle().ids())
    }

    @Test fun removing() {
        val queue = mixed.next(reverse)!!
        assertEquals("C A B P2 P3", queue.remove(queue.uid("P1")).ids())
        assertEquals("C", queue.remove(queue.uid("P1")).now())
        assertEquals(queue, queue.remove(queue.uid("C")))
        assertEquals("P1 P2 P3", mixed.clearManual().ids())
    }

    @Test fun endOfTheQueue() {
        val end = album.jumpTo(album.uid("P3"))
        assertNull(end.afterEnd(reverse))
        assertEquals("P1", end.copy(repeat = Repeat.All).afterEnd(reverse)!!.now())
        assertEquals("P3", end.copy(repeat = Repeat.One).afterEnd(reverse)!!.now())
        assertNull(PlayQueue().next(reverse))
    }

    @Test fun repeatingDropsManualSongsAndAvoidsTheSameSongTwice() {
        val all = mixed.copy(repeat = Repeat.All).shuffle(reverse)
        val end = all.jumpTo(all.uid("P2"))
        val last = generateSequence(end) { q -> if (q.cursor < q.items.lastIndex) q.next(reverse) else null }.last()
        val again = last.next(reverse)!!
        assertEquals(setOf("P1", "P2", "P3"), again.items.map { it.song.id }.toSet())
        assertTrue(again.now() != last.now())
    }

    @Test fun theNextRoundIsThereOnTheLastSong() {
        val all = PlayQueue.of(songs("a", "b", "c", "d"), repeat = Repeat.All)
        val list = all.jumpTo(all.uid("d")).goRound(reverse)
        assertEquals("d a b c", list.ids())
        assertEquals("c", list.previous()!!.now())
        assertEquals("c d a b", list.previous()!!.goRound(reverse).ids())
        val mixed = all.shuffle(reverse)
        assertEquals("a d c b", mixed.ids())
        assertEquals(mixed, mixed.goRound(reverse))
        val end = mixed.jumpTo(mixed.uid("b")).goRound(reverse)
        assertEquals("b d a c", end.ids())
        assertEquals(3, end.loose.size)
        assertEquals("c", end.previous()!!.now())
        assertEquals("a b c d", end.unshuffle().ids())
        assertEquals("b", end.unshuffle().now())
        val once = mixed.copy(repeat = Repeat.Off)
        assertEquals("a d c b", once.jumpTo(once.uid("b")).goRound(reverse).ids())
    }

    @Test fun aRoundAfterASongAddedByHand() {
        val one = PlayQueue.of(songs("a"), repeat = Repeat.All)
        assertEquals(one, one.goRound(reverse))
        val added = one.addToQueue(songs("X")).next(reverse)!!
        assertEquals("X a", added.goRound(reverse).ids())
        assertEquals("X a", added.goRound(reverse).shuffle(reverse).ids())
        assertEquals("a", added.goRound(reverse).next(reverse)!!.goRound(reverse).now())
    }

    /** However long it plays, there is always something next and no song is missing from a round. */
    @Test fun goesRoundForever() {
        val random = Random(3)
        val order = { list: List<Song> -> Shuffle.pure(list, random) }
        var queue = PlayQueue.of(songs("a", "b", "c", "d", "e"), repeat = Repeat.All).shuffle(order)
        val heard = List(400) {
            assertTrue(queue.upcoming.isNotEmpty())
            queue.now()!!.also { queue = queue.next(order)!!.goRound(order) }
        }
        assertTrue(heard.zipWithNext().all { (a, b) -> a != b })
        assertTrue(heard.windowed(9).all { it.toSet().size == 5 })
    }

    @Test fun survivesSaving() {
        val on = mixed.shuffle(reverse)
        assertEquals(on, LoomJson.decodeFromString<PlayQueue>(LoomJson.encodeToString(on)))
    }

    @Test fun balancedShuffleSpreadsArtistsAndDelaysRecentSongs() {
        val list = (0 until 200).map { Song("$it", "$it", artist = "artist ${it % 10}") }
        val heard = (0 until 50).associate { "$it" to 1_000_000L }
        repeat(20) { seed ->
            val order = Shuffle.balanced(list, heard, 1_000_000L, Random(seed))
            assertEquals(list.indices.toSet(), order.toSet())
            val together = order.zipWithNext().count { (a, b) -> list[a].artist == list[b].artist }
            assertTrue(together <= 2, "$together together")
            val recentEarly = order.take(50).count { it < 50 }
            assertTrue(recentEarly <= 8, "$recentEarly recent songs early")
        }
        assertEquals(emptyList(), Shuffle.balanced(emptyList(), emptyMap(), 0))
    }

    @Test fun someSongsOfAHugeLibraryAreTakenFromAllOfIt() {
        val library = (0 until 2000).map { Song("$it", "$it") }
        val random = Random(1)
        val some = Shuffle.some(library, 500, random)
        assertEquals(500, some.map { it.id }.toSet().size)
        // A quarter of them, more or less, comes from each quarter of the library.
        val quarters = some.groupingBy { it.id.toInt() / 500 }.eachCount()
        assertEquals(4, quarters.size)
        assertTrue(quarters.values.all { it in 90..160 }, "$quarters")
        assertTrue(Shuffle.some(library, 500, random) != some)
        assertEquals(library.take(3).toSet(), Shuffle.some(library.take(3), 500, random).toSet())
        assertEquals(emptyList(), Shuffle.some(emptyList(), 500, random))
    }

    @Test fun onlySongsNobodyPlacedAreBroughtForward() {
        val plain = PlayQueue.of(songs("A", "B", "C", "D"))
        assertEquals("A B C D", plain.bringNext(plain.uid("D")).ids())
        val mixed = plain.shuffle { it.indices.toList() }
        assertEquals("A D B C", mixed.bringNext(mixed.uid("D")).ids())
        assertEquals("A B C D", mixed.bringNext(mixed.uid("D")).unshuffle().ids())
        assertTrue(mixed.addToQueue(songs("X")).loose.isEmpty())
        val moved = mixed.move(mixed.uid("D"), mixed.uid("B"))
        assertTrue(moved.loose.isEmpty())
        assertEquals(3, moved.unshuffle().shuffle { it.indices.toList() }.loose.size)
    }
}
