package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals

class PlaylistOrderTest {
    private val lists = listOf(
        Playlist("1", "zeta", changed = "2026-01-02T00:00:00Z"),
        Playlist("2", "Árbol", changed = "2026-03-01T00:00:00Z"),
        Playlist("3", "Beta"),
    )

    private fun ids(order: PlaylistOrder) = order.arrange(lists).joinToString("") { it.id }

    @Test fun byName() = assertEquals("231", ids(PlaylistOrder()))

    @Test fun byDate() = assertEquals("213", ids(PlaylistOrder(PlaylistSort.Recent)))

    @Test fun byHandWithNewAndDeletedOnes() = assertEquals("312", ids(PlaylistOrder(PlaylistSort.Custom, listOf("1", "gone", "2"))))

    @Test fun whatIsMovedTakesThePlaceOfAnother() {
        assertEquals("bcad", "abcd".toList().moved(0, 2).joinToString(""))
        assertEquals("dabc", "abcd".toList().moved(3, 0).joinToString(""))
        assertEquals("abcd", "abcd".toList().moved(1, 4).joinToString(""))
    }

    private fun song(id: String, album: String?, cover: String? = "c$id") = Song(id, albumId = album, coverArt = cover)

    @Test fun aPlaylistWithoutCoverHasThoseOfItsSongs() {
        val songs = listOf(song("1", "a"), song("2", "a"), song("3", "b"), song("4", "c", null), song("5", null), song("6", "d"), song("7", "e"))
        assertEquals(listOf("mine"), Playlist("p", coverArt = "mine").pictures(songs))
        assertEquals(listOf("c1", "c3", "c5", "c6"), Playlist("p").pictures(songs))
        // Three would leave a hole.
        assertEquals(listOf("c1"), Playlist("p").pictures(songs.take(5)))
        assertEquals(emptyList(), Playlist("p").pictures(emptyList()))
    }
}
