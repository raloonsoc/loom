package loom.data

import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import loom.core.Playlist
import loom.core.Song
import loom.core.moved

class OpenPlaylistsTest {
    private var server = "abcd"
    private var down = false
    private val written = ArrayList<String>()
    private var before: String? = null
    private val lists = OpenPlaylists({ before?.let(::list) }, { written += it.entry.ids }) { answer { list(server) } }

    private fun list(songs: String) = Playlist("p", entry = songs.map { Song("$it") })
    private val List<Song>.ids get() = joinToString("") { it.id }
    private val shown get() = lists.songs("p")?.ids

    private suspend fun <T> answer(work: () -> T): T {
        yield()
        if (down) throw IOException("no connection")
        return work()
    }

    private fun CoroutineScope.move(from: Int, to: Int) = async(start = CoroutineStart.UNDISPATCHED) {
        runCatching {
            lists.change("p", { it.moved(from, to) }) {
                answer { server = server.toList().moved(from, to).joinToString("") }
            }
        }
    }

    @Test fun aMoveIsShownAtOnceAndReachesTheServer() = runBlocking {
        lists.refresh("p")
        val move = move(0, 2)
        assertEquals("bcad", shown)
        assertEquals("abcd", server)
        move.await().getOrThrow()
        assertEquals("bcad", shown)
        assertEquals("bcad", server)
        assertEquals("bcad", written.last())
    }

    @Test fun aRefusedMoveGoesBack() = runBlocking {
        lists.refresh("p")
        val move = async(start = CoroutineStart.UNDISPATCHED) {
            assertFailsWith<IOException> { lists.change("p", { it.moved(3, 0) }) { answer { throw IOException("refused") } } }
        }
        assertEquals("dabc", shown)
        move.await()
        assertEquals("abcd", shown)
    }

    @Test fun withoutConnectionNothingLooksChanged() = runBlocking {
        lists.refresh("p")
        down = true
        val moves = listOf(move(3, 0), move(1, 2))
        moves.forEach {
            assertNotNull(it.await().exceptionOrNull())
            assertEquals("abcd", shown)
        }
    }

    @Test fun quickChangesEndUpInOrder() = runBlocking {
        lists.refresh("p")
        val moves = listOf(move(0, 3), move(0, 1), move(2, 0))
        val last = "dcba"
        assertEquals(last, shown)
        moves.forEach {
            it.await().getOrThrow()
            assertEquals(last, shown)
        }
        assertEquals(last, server)
    }

    @Test fun whatTheServerHasIsShownAfterAChangeThatFails() = runBlocking {
        lists.refresh("p")
        server = "abcde"
        assertFailsWith<IOException> { lists.change("p", { it.moved(0, 1) }) { throw IOException("changed") } }
        assertEquals("abcde", shown)
    }

    @Test fun whatWasKeptIsShownWithoutConnection() = runBlocking<Unit> {
        before = "ab"
        down = true
        val state = lists.open("p").first { !it.loading }
        assertEquals("ab", state.data?.entry?.ids)
        assertNotNull(state.error)
    }

    @Test fun aListThatHasNotChangedIsNotWrittenAgain() = runBlocking {
        lists.refresh("p")
        lists.refresh("p")
        assertEquals(listOf("abcd"), written)
    }

    @Test fun aDeletedListIsForgotten() = runBlocking {
        lists.refresh("p")
        lists.forget("p")
        assertEquals(null, shown)
    }
}
