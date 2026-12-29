package bloom.core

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
}
