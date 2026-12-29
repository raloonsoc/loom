package loom.data

import java.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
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
}
