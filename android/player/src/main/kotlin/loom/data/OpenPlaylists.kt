package loom.data

import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import loom.core.Playlist
import loom.core.Song

/**
 * The playlists whose songs have been looked at. What is shown is ahead of the server while it is told of a change.
 * Used only from the main thread.
 */
class OpenPlaylists(
    private val kept: suspend (id: String) -> Playlist? = { null },
    private val keep: suspend (Playlist) -> Unit = {},
    private val read: suspend (id: String) -> Playlist,
) {
    private val shown = MutableStateFlow<Map<String, Playlist>>(emptyMap())
    /** As the server has them. */
    private val saved = HashMap<String, Playlist>()
    /** As they were last kept. */
    private val written = HashMap<String, Playlist>()
    /** How many changes of each one the server has not answered yet. */
    private val changing = HashMap<String, Int>()
    private val turns = HashMap<String, Mutex>()

    /** Shows what was kept, and then what the server says. */
    fun open(id: String): Flow<Loaded<Playlist>> = combine(reading(id), shown) { state, all -> state.copy(data = all[id]) }

    private fun reading(id: String): Flow<Loaded<Playlist>> = flow {
        if (id !in saved) {
            val old = kept(id)
            if (old != null && id !in saved) {
                written[id] = old
                show(old)
            }
        }
        emit(Loaded())
        try {
            refresh(id)
            emit(Loaded(loading = false))
        } catch (error: IOException) {
            emit(Loaded(error = error, loading = false))
        }
    }

    suspend fun refresh(id: String) = turn(id).withLock { readNow(id) }

    /** What the server last said. */
    fun known(id: String): Playlist? = saved[id]

    fun songs(id: String): List<Song>? = shown.value[id]?.entry

    fun forget(id: String) {
        saved -= id
        written -= id
        shown.update { it - id }
    }

    /** Makes the [edit] here at once, and then on the server with [tell]. It goes back if the server refuses. */
    suspend fun change(id: String, edit: (List<Song>) -> List<Song>, tell: suspend () -> Unit) {
        shown.update { all -> all[id]?.let { all + (id to it.with(edit)) } ?: all }
        changing[id] = (changing[id] ?: 0) + 1
        turn(id).withLock {
            try {
                tell()
                saved[id]?.let { saved[id] = it.with(edit) }
            } catch (error: Exception) {
                // Also the changes made on top of this one, which no longer make sense.
                goBack(id)
                throw error
            } finally {
                val left = (changing[id] ?: 1) - 1
                if (left > 0) changing[id] = left else {
                    changing -= id
                    goBack(id)
                }
                // An answer lost on its way does not mean that nothing changed.
                try {
                    readNow(id)
                } catch (_: IOException) {
                }
            }
        }
    }

    private suspend fun readNow(id: String) {
        val fresh = read(id)
        show(fresh)
        if (fresh != written.put(id, fresh)) keep(fresh)
    }

    private fun show(list: Playlist) {
        saved[list.id] = list
        if (list.id !in changing) goBack(list.id)
    }

    private fun goBack(id: String) = shown.update { all -> saved[id]?.let { all + (id to it) } ?: all }

    private fun turn(id: String) = turns.getOrPut(id, ::Mutex)

    private fun Playlist.with(edit: (List<Song>) -> List<Song>) = copy(entry = edit(entry))
}
