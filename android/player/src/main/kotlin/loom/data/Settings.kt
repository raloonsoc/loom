package loom.data

import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

enum class ThemeMode { System, Light, Dark }

enum class AlbumLayout { Grid, List }

class Settings(context: Context, watch: Boolean = false) {
    private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)

    val theme = Entry("theme", ThemeMode.System, { ThemeMode.entries[it as Int] }, { it.ordinal })
    val albumLayout = Entry("albumLayout", AlbumLayout.Grid, { AlbumLayout.entries[it as Int] }, { it.ordinal })
    val balancedShuffle = plain("balancedShuffle", true)
    /** Only means something on a server that can join songs. */
    val autoMix = plain("autoMix", false)
    val crossfadeSeconds = plain("crossfade", 0)
    val levelVolume = plain("levelVolume", true)
    val retrySeconds = plain("retrySeconds", 15)
    val skipWhenOffline = plain("skipWhenOffline", true)
    val preload = plain("preload", true)
    val cacheMb = plain("cacheMb", if (watch) 500 else 1024)
    val wifiBitRate = plain("wifiBitRate", if (watch) 128 else 0)
    val mobileBitRate = plain("mobileBitRate", if (watch) 128 else 0)
    val downloadOnMobile = plain("downloadOnMobile", false)
    val keepUpdated = plain("keepUpdated", true)

    private fun <T : Any> plain(key: String, default: T): Entry<T> {
        @Suppress("UNCHECKED_CAST")
        return Entry(key, default, { it as T }, { it })
    }

    inner class Entry<T>(private val key: String, default: T, read: (Any) -> T, private val write: (T) -> Any) {
        private val state = MutableStateFlow(prefs.all[key]?.let(read) ?: default)
        val flow: StateFlow<T> get() = state
        var value: T
            get() = state.value
            set(new) {
                state.value = new
                val edit = prefs.edit()
                when (val raw = write(new)) {
                    is Int -> edit.putInt(key, raw)
                    is Boolean -> edit.putBoolean(key, raw)
                    else -> error("Unsupported setting $key")
                }
                edit.apply()
            }
    }
}
