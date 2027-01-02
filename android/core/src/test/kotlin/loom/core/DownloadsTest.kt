package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals

class DownloadsTest {
    private val album = DownloadKey.album("1")
    private val playlist = DownloadKey.playlist("1")

    @Test fun anAlbumAndAPlaylistWithTheSameIdAreDifferent() {
        assertNotEquals(album, playlist)
        assertNotEquals(album.stored, playlist.stored)
        for (key in listOf(album, playlist, DownloadKey.album("a/b"))) assertEquals(key, DownloadKey.read(key.stored))
    }

    @Test fun whatWasStoredBeforeAlbumsIsAPlaylist() {
        assertEquals(playlist, DownloadKey.read("1"))
        assertEquals("1", playlist.stored)
    }

    @Test fun onlyPlaylistsAreAskedForAgain() =
        assertEquals(listOf("1", "2"), listOf(playlist, album, DownloadKey.playlist("2")).playlistIds)

    @Test fun theLastOneDownloadedIsFirstAndThoseFromBeforeKeepTheirOrder() {
        val old = listOf("b", "gone", "a").map(DownloadKey::playlist)
        val added = mapOf(playlist to 10L, album to 20L)
        assertEquals(
            listOf(album, playlist) + listOf("a", "b", "gone").map(DownloadKey::playlist),
            (old + playlist + album).lastFirst(added, listOf("1", "a", "b")),
        )
    }

    @Test fun eachListIsCompletedBeforeTheNextOne() {
        val old = DownloadKey.playlist("old")
        val missing = mapOf(album to listOf("x", "y"), playlist to listOf("y", "z"), old to listOf("w"))
        assertEquals(listOf("w", "y", "z", "x"), missing.inTurn(mapOf(playlist to 10L, album to 20L)))
    }

    @Test fun aSplitAlbumIsKnownByAnyOfItsParts() {
        val all = setOf(DownloadKey.album("b"), DownloadKey.playlist("a"))
        assertEquals(listOf(DownloadKey.album("b")), all.ofAlbum(listOf("a", "b", "c")))
        assertEquals(emptyList(), all.ofAlbum(listOf("a")))
    }

    @Test fun progressIsCompleteWithAllItsSongs() {
        assertEquals(false, ListProgress(2, 3, 0).complete)
        assertEquals(true, ListProgress(3, 3, 0).complete)
    }
}
