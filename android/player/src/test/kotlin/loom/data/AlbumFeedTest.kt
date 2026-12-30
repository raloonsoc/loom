package loom.data

import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlinx.coroutines.runBlocking
import loom.core.Album
import loom.core.AlbumPage

class AlbumFeedTest {
    private fun page(next: Int?, vararg ids: String) = AlbumPage(ids.map { Album(it) }, next)
    private fun AlbumFeed.ids() = albums.value.data?.map { it.id }

    @Test fun anAlbumThatMovesToTheNextPageIsShownOnce() = runBlocking {
        val feed = AlbumFeed({ it }) { from -> if (from == 0) page(2, "1", "2") else page(null, "2", "3") }
        feed.open()
        feed.more()
        assertEquals(listOf("1", "2", "3"), feed.ids())
        feed.more()
        assertEquals(listOf("1", "2", "3"), feed.ids())
    }

    @Test fun aPageWithNothingToShowIsSkipped() = runBlocking {
        val feed = AlbumFeed({ it }) { from -> if (from < 4) page(from + 2) else page(null, "5") }
        feed.open()
        assertEquals(listOf("5"), feed.ids())
    }

    @Test fun albumsAreCountedOnlyWhenAllAreKnown() = runBlocking {
        val feed = AlbumFeed({ it }, { listOf(Album("old")) }) { from -> if (from == 0) page(2, "1", "2") else page(null, "2", "3") }
        assertNull(feed.total.value)
        feed.open()
        assertNull(feed.total.value)
        feed.more()
        assertEquals(3, feed.total.value)
    }

    @Test fun aPartOfAnAlbumIsNotCounted() = runBlocking {
        val feed = AlbumFeed({ it.take(1) }) { page(null, "1", "2") }
        feed.open()
        assertEquals(1, feed.total.value)
    }

    @Test fun whatWasReadStaysWhenThereIsNoMore() = runBlocking {
        var broken = true
        val feed = AlbumFeed({ it }) { from -> if (from == 0) page(1, "1") else if (broken) throw IOException("no") else page(null, "2") }
        feed.open()
        feed.more()
        assertEquals(listOf("1"), feed.ids())
        assertNotNull(feed.albums.value.error)
        broken = false
        feed.more()
        assertEquals(listOf("1", "2"), feed.ids())
    }

    @Test fun theFirstPageIsKeptForWhenThereIsNoConnection() = runBlocking {
        var kept: List<Album>? = null
        fun feed(read: suspend (Int) -> AlbumPage) = AlbumFeed({ it }, { kept }, { kept = it }, read)
        feed { from -> if (from == 0) page(1, "1") else page(null, "2") }.run { open(); more() }
        assertEquals(listOf("1"), kept?.map { it.id })

        var broken = true
        val later = feed { if (broken) throw IOException("no") else page(null, "3") }
        later.open()
        assertEquals(listOf("1"), later.ids())
        assertNotNull(later.albums.value.error)
        broken = false
        later.open()
        assertEquals(listOf("3"), later.ids())
        assertEquals(listOf("3"), kept?.map { it.id })
    }
}
