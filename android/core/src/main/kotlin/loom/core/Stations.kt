package loom.core

/** Many stations give the address of a small list with where they are really heard. */
object Stations {
    fun isList(url: String): Boolean = url.substringBefore('?').substringBefore('#').lowercase().let { path -> LISTS.any(path::endsWith) }

    /** Of a list in either of the usual forms: `File1=address`, or the address alone. */
    fun firstStream(text: String): String? = text.lineSequence()
        .map { line -> line.trim().let { if (it.startsWith("file", ignoreCase = true)) it.substringAfter('=').trim() else it } }
        .firstOrNull { it.startsWith("http://", ignoreCase = true) || it.startsWith("https://", ignoreCase = true) }

    private val LISTS = listOf(".pls", ".m3u", ".m3u8")
}
