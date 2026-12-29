package loom.data

import java.time.LocalDate
import java.time.ZonedDateTime
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import loom.Engine
import loom.core.Home
import loom.core.HomeLists

/** The albums of Listen now. The last answer is kept to have something to show at once, also offline. */
class HomePage(private val graph: Engine) {
    private val shown = MutableStateFlow(Loaded<Home>())
    private val turn = Mutex()
    private var openFor: String? = null
    private var lists = HomeLists()
    private var readAt = 0L

    val current: StateFlow<Loaded<Home>> get() = shown

    /** Shows what there is and reads it again if it is old. With [all], in any case, and it draws new random albums. */
    suspend fun open(all: Boolean = false) {
        val account = graph.accounts.current.value ?: return
        turn.withLock {
            if (openFor != account.key) {
                shown.value = Loaded()
                graph.library.switchTo(account)
                lists = graph.files.read(account.key, "home") ?: HomeLists()
                readAt = 0
                openFor = account.key
                show(account)
            }
            if (!all && System.currentTimeMillis() - readAt in 0..RECENT_ENOUGH) return@withLock show(account)
            val (fresh, error) = lists.refreshed(LocalDate.now().toEpochDay(), all) { graph.library.albums(account, it, SIZE) }
            if (fresh != lists) graph.files.write(account.key, "home", fresh)
            lists = fresh
            if (error == null) readAt = System.currentTimeMillis()
            show(account)
            shown.update { it.copy(error = error, loading = false) }
        }
        // The whole library is only needed for the anniversaries, so once a day is enough.
        graph.library.openCatalog(DAY)
        turn.withLock { if (openFor == account.key) show(account) }
    }

    private suspend fun show(account: Account) {
        val library = graph.library.searchable.value
        val home = withContext(Dispatchers.Default) { Home.of(lists, library?.albums.orEmpty(), account.key, ZonedDateTime.now()) }
        shown.update { it.copy(data = if (home.isEmpty && it.loading) null else home) }
    }

    private companion object {
        const val SIZE = 12
        const val RECENT_ENOUGH = 120_000L
        const val DAY = 24 * 3_600_000L
    }
}
