package loom.core

import kotlin.random.Random
import kotlinx.serialization.Serializable

enum class Repeat { Off, All, One }

@Serializable
data class QueueItem(val uid: Long, val song: Song, val manual: Boolean = false)

/**
 * What plays and in which order. Immutable, so undoing is going back to an earlier value.
 *
 * Songs added by hand always sit together right after the current one, before the rest of the
 * list being played. [unshuffled] keeps the original order of that list while shuffle is on.
 */
@Serializable
data class PlayQueue(
    val items: List<QueueItem> = emptyList(),
    val cursor: Int = 0,
    val source: String? = null,
    val repeat: Repeat = Repeat.Off,
    val unshuffled: List<QueueItem>? = null,
    /** The user moved songs around, so their order means something even while shuffled. */
    val arranged: Boolean = false,
    private val anchor: Long? = null,
    private val nextUid: Long = 0,
) {
    val current get() = items.getOrNull(cursor)
    val shuffled get() = unshuffled != null
    val upcoming get() = items.drop(cursor + 1)
    val pendingManual get() = items.asSequence().drop(cursor + 1).takeWhile { it.manual }.count()
    val isEmpty get() = items.isEmpty()

    fun playNext(songs: List<Song>) = insert(songs, 0)

    fun addToQueue(songs: List<Song>) = insert(songs, pendingManual)

    private fun insert(songs: List<Song>, offset: Int): PlayQueue {
        if (songs.isEmpty()) return this
        if (isEmpty) return of(songs, repeat = repeat)
        val added = songs.mapIndexed { i, song -> QueueItem(nextUid + i, song, manual = true) }
        val at = cursor + 1 + offset
        return copy(items = items.take(at) + added + items.drop(at), nextUid = nextUid + songs.size)
    }

    /** The song after the current one when it ends by itself, or null when the music stops. */
    fun afterEnd(reshuffle: (List<Song>) -> List<Int>): PlayQueue? =
        if (repeat == Repeat.One) this else next(reshuffle)

    fun next(reshuffle: (List<Song>) -> List<Int>): PlayQueue? = when {
        cursor + 1 < items.size -> copy(cursor = cursor + 1)
        repeat == Repeat.Off || isEmpty -> null
        else -> restart(reshuffle)
    }

    private fun restart(reshuffle: (List<Song>) -> List<Int>): PlayQueue {
        val list = (unshuffled ?: items).filterNot { it.manual }
        if (list.isEmpty()) return copy(cursor = 0)
        if (!shuffled) return copy(items = list, cursor = 0)
        var order = reshuffle(list.map { it.song }).map(list::get)
        // Never the same song twice in a row across the restart.
        if (order.size > 1 && order.first().uid == current?.uid) order = order.drop(1) + order.first()
        return copy(items = order, cursor = 0, anchor = null, arranged = false)
    }

    /**
     * On the last song of a list that repeats, puts the next round after it, so that what follows can be
     * seen and changed before it plays. The song before goes at the very end, where going back looks for it.
     */
    fun goRound(reshuffle: (List<Song>) -> List<Int>): PlayQueue {
        val now = current
        if (repeat != Repeat.All || now == null || cursor < items.lastIndex) return this
        val list = (unshuffled ?: items).filterNot { it.manual || it.uid == now.uid }
        if (list.isEmpty()) return this
        if (!shuffled) return copy(items = listOf(now) + list, cursor = 0)
        val before = items.getOrNull(cursor - 1)?.uid
        val (last, rest) = reshuffle(list.map { it.song }).map(list::get).partition { it.uid == before }
        return copy(items = listOf(now) + rest + last, cursor = 0, anchor = lastListed()?.uid ?: anchor, arranged = false)
    }

    fun previous(): PlayQueue? {
        if (cursor == 0) return if (repeat == Repeat.All && items.size > 1) copy(cursor = items.lastIndex) else null
        val target = cursor - 1
        val (manual, rest) = items.drop(target + 1).partition { it.manual }
        return copy(items = items.take(target + 1) + manual + rest, cursor = target)
    }

    /** Jumping over songs added by hand leaves them waiting right after the chosen one. */
    fun jumpTo(uid: Long): PlayQueue {
        val target = items.indexOfFirst { it.uid == uid }
        if (target <= cursor) return if (target < 0) this else copy(cursor = target)
        if (items[target].manual) return copy(cursor = target)
        val skipped = items.subList(cursor + 1, cursor + 1 + pendingManual)
        val rest = items.take(cursor + 1) + items.subList(cursor + 1 + skipped.size, target + 1)
        return copy(items = rest + skipped + items.drop(target + 1), cursor = rest.lastIndex)
    }

    fun remove(uid: Long): PlayQueue {
        val at = items.indexOfFirst { it.uid == uid }
        if (at < 0 || at == cursor) return this
        return copy(
            items = items.filterNot { it.uid == uid },
            unshuffled = unshuffled?.filterNot { it.uid == uid },
            cursor = if (at < cursor) cursor - 1 else cursor,
        )
    }

    fun clearManual(): PlayQueue {
        val count = pendingManual
        return copy(items = items.take(cursor + 1) + items.drop(cursor + 1 + count))
    }

    /** Moves an upcoming song to where [targetUid] is. It joins the group it lands in. */
    fun move(uid: Long, targetUid: Long): PlayQueue {
        val from = items.indexOfFirst { it.uid == uid }
        val to = items.indexOfFirst { it.uid == targetUid }
        if (from <= cursor || to <= cursor || from == to) return this
        val list = items.toMutableList()
        val item = list.removeAt(from)
        list.add(to, item)
        val manualAfter = list.getOrNull(to + 1)?.manual == true
        val manualBefore = to - 1 == cursor || list[to - 1].manual
        val manual = manualAfter || (item.manual && manualBefore)
        list[to] = item.copy(manual = manual)
        val base = when {
            unshuffled == null || manual == item.manual -> unshuffled
            manual -> unshuffled.filterNot { it.uid == uid }
            else -> unshuffled + list[to]
        }
        return copy(items = list, unshuffled = base, arranged = true)
    }

    /** Upcoming songs whose order nobody chose. */
    val loose get() = if (!shuffled || arranged || pendingManual > 0) emptyList() else upcoming

    /** Plays one of the [loose] songs sooner. */
    fun bringNext(uid: Long): PlayQueue {
        val item = loose.find { it.uid == uid } ?: return this
        return copy(items = items.take(cursor + 1) + item + upcoming.filterNot { it.uid == uid })
    }

    fun shuffle(order: (List<Song>) -> List<Int>): PlayQueue {
        val now = current
        if (shuffled || now == null) return this
        val pending = items.subList(cursor + 1, cursor + 1 + pendingManual)
        val list = items.filterNot { it.manual }
        val rest = list.filterNot { it.uid == now.uid }
        val mixed = order(rest.map { it.song }).map(rest::get)
        return copy(
            items = listOf(now) + pending + mixed,
            cursor = 0,
            unshuffled = list,
            anchor = lastListed()?.uid,
            arranged = false,
        )
    }

    fun unshuffle(): PlayQueue {
        val list = unshuffled ?: return this
        val now = current ?: return copy(unshuffled = null)
        val pending = items.subList(cursor + 1, cursor + 1 + pendingManual)
        val from = lastListed()?.uid ?: anchor
        val at = list.indexOfFirst { it.uid == from } + 1
        val before = if (now.manual) list.take(at) + now else list.take(at)
        return copy(
            items = before + pending + list.drop(at),
            cursor = (before.size - 1).coerceAtLeast(0),
            unshuffled = null,
            anchor = null,
            arranged = false,
        )
    }

    private fun lastListed() = items.take(cursor + 1).lastOrNull { !it.manual }

    companion object {
        fun of(songs: List<Song>, start: Int = 0, source: String? = null, repeat: Repeat = Repeat.Off) = PlayQueue(
            items = songs.mapIndexed { i, song -> QueueItem(i.toLong(), song) },
            cursor = start.coerceIn(0, (songs.size - 1).coerceAtLeast(0)),
            source = source,
            repeat = repeat,
            nextUid = songs.size.toLong(),
        )

        /** Starts [songs] already shuffled, with no particular song first. */
        fun shuffled(songs: List<Song>, source: String?, repeat: Repeat, order: (List<Song>) -> List<Int>): PlayQueue {
            val plain = of(songs, 0, source, repeat)
            return plain.copy(items = order(songs).map(plain.items::get), unshuffled = plain.items)
        }
    }
}

object Shuffle {
    fun pure(songs: List<Song>, random: Random = Random): List<Int> = songs.indices.shuffled(random)

    /** At most so many of them, any of them. */
    fun some(songs: List<Song>, most: Int, random: Random = Random): List<Song> = songs.shuffled(random).take(most)

    /**
     * Random, but spreads each artist evenly over the list and pushes back what was heard lately.
     * [heard] maps a song id to when it last played; anything within [memoryMs] counts as recent.
     */
    fun balanced(
        songs: List<Song>,
        heard: Map<String, Long>,
        now: Long,
        random: Random = Random,
        memoryMs: Long = 7L * 24 * 3600 * 1000,
    ): List<Int> {
        fun recency(i: Int): Double {
            val at = heard[songs[i].id] ?: return 0.0
            return (1.0 - (now - at).toDouble() / memoryMs).coerceIn(0.0, 1.0)
        }
        val place = DoubleArray(songs.size)
        songs.indices.groupBy { songs[it].artist?.lowercase() ?: "\u0000$it" }.values.forEach { group ->
            val offset = random.nextDouble()
            group.map { it to recency(it) + random.nextDouble() * 0.5 }.sortedBy { it.second }
                .forEachIndexed { n, (i, _) ->
                    val jitter = (random.nextDouble() - 0.5) * 0.3
                    place[i] = (n + offset + jitter) / group.size + recency(i) * 0.6
                }
        }
        val order = songs.indices.sortedBy { place[it] }.toMutableList()
        for (i in 1 until order.size) {
            if (!sameArtist(songs, order[i], order[i - 1])) continue
            val swap = (i + 1 until minOf(order.size, i + 40)).firstOrNull { !sameArtist(songs, order[it], order[i - 1]) }
            if (swap != null) order.add(i, order.removeAt(swap))
        }
        return order
    }

    private fun sameArtist(songs: List<Song>, a: Int, b: Int) =
        songs[a].artist != null && songs[a].artist.equals(songs[b].artist, ignoreCase = true)
}
