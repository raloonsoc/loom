package loom.core

data class ListProgress(val done: Int, val total: Int, val bytes: Long) {
    val complete get() = done >= total
}

/** What was downloaded whole. In some servers an album and a playlist can have the same id. */
data class DownloadKey(val kind: Kind, val id: String) {
    enum class Kind { Album, Playlist }

    /** Playlists go by their id alone, as they did when nothing else could be downloaded. */
    val stored get() = if (kind == Kind.Album) ALBUM + id else id

    companion object {
        private const val ALBUM = "album/"

        fun album(id: String) = DownloadKey(Kind.Album, id)

        fun playlist(id: String) = DownloadKey(Kind.Playlist, id)

        fun read(stored: String) = if (stored.startsWith(ALBUM)) album(stored.removePrefix(ALBUM)) else playlist(stored)
    }
}

/** What to show of a download, also when the server cannot be asked. */
data class DownloadHead(val title: String, val artist: String? = null, val cover: String? = null, val added: Long = 0)

/** The only ones that change, so the server is asked for them again. */
val Iterable<DownloadKey>.playlistIds get() = filter { it.kind == DownloadKey.Kind.Playlist }.map { it.id }

/** Those of an album that the server may have split, by the [ids] of its parts. */
fun Set<DownloadKey>.ofAlbum(ids: List<String>): List<DownloadKey> = ids.map(DownloadKey::album).filter { it in this }

/** The last one [added] first. When the older ones were is not known: they go at the end, in the order of [playlists]. */
fun Collection<DownloadKey>.lastFirst(added: Map<DownloadKey, Long>, playlists: List<String>): List<DownloadKey> {
    val place = playlists.withIndex().associate { it.value to it.index }
    return sortedWith(compareByDescending<DownloadKey> { added[it] ?: 0L }.thenBy { place[it.id] ?: Int.MAX_VALUE })
}

/** The songs to fetch, each one once. A list is completed before the one [added] after it. */
fun Map<DownloadKey, List<String>>.inTurn(added: Map<DownloadKey, Long>): List<String> =
    entries.sortedBy { added[it.key] ?: 0L }.flatMap { it.value }.distinct()
