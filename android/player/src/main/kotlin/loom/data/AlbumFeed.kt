package loom.data

import java.io.IOException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import loom.core.Album
import loom.core.AlbumPage

/** All the albums of a list, read a page at a time as they are looked at. The first page is kept to have something to show offline. */
class AlbumFeed(
    private val join: (List<Album>) -> List<Album>,
    private val kept: suspend () -> List<Album>? = { null },
    private val keep: suspend (List<Album>) -> Unit = {},
    private val read: suspend (offset: Int) -> AlbumPage,
) {
    private val shown = MutableStateFlow(Loaded<List<Album>>())
    private val turn = Mutex()
    private var all = emptyList<Album>()
    private var next: Int? = 0
    private var openedAt = 0L

    val albums: StateFlow<Loaded<List<Album>>> get() = shown

    /** Starts from the first page if it was read long ago. */
    suspend fun open() = turn.withLock {
        if (all.isNotEmpty() && System.currentTimeMillis() - openedAt in 0..LASTS) return@withLock
        openedAt = System.currentTimeMillis()
        if (shown.value.data == null) kept()?.let { shown.value = Loaded(join(it)) }
        page(0, emptyList())
    }

    suspend fun more() = turn.withLock { next?.let { page(it, all) } }

    private suspend fun page(from: Int, before: List<Album>) {
        shown.update { it.copy(error = null, loading = true) }
        try {
            var page = read(from)
            // Everything in it may be from outside the library.
            while (page.albums.isEmpty()) page = read(page.next ?: break)
            // Lists change while they are read, so an album can come again in the next page.
            all = (before + page.albums).distinctBy { it.id }
            next = page.next
            shown.value = Loaded(join(all), loading = false)
            if (from == 0) keep(all)
        } catch (error: IOException) {
            shown.update { it.copy(error = error, loading = false) }
        }
    }

    private companion object {
        const val LASTS = 600_000L
    }
}
