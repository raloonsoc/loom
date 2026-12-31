package loom.core

import java.util.Locale
import kotlinx.serialization.Serializable

/** What the server has read about an artist, from the services it asks. */
@Serializable
data class ArtistInfo(val text: String? = null, val similar: List<Artist> = emptyList())

enum class Release { Album, Ep, Single }

val Album.release: Release
    get() = when {
        releaseTypes.any { it.equals("ep", true) } -> Release.Ep
        releaseTypes.any { it.equals("single", true) } -> Release.Single
        else -> Release.Album
    }

/** Those without a year go last, and those of the same year stay as the server has them. */
val Artist.newestFirst: List<Album> get() = album.sortedByDescending { it.year ?: 0 }

val Artist.picture: String? get() = coverArt ?: newestFirst.firstNotNullOfOrNull { it.coverArt }

/** "2 albums · 5 singles & EPs", without those there are none of. */
val Artist.releases: String
    get() {
        val all = album.groupingBy { it.release }.eachCount()
        fun some(kind: Release, name: String) = all[kind]?.let { "%,d %s".format(Locale.US, it, if (it == 1) name else "${name}s") }
        val single = all[Release.Single]
        val ep = all[Release.Ep]
        val short = if (single != null && ep != null) "%,d singles & EPs".format(Locale.US, single + ep) else some(Release.Single, "single") ?: some(Release.Ep, "EP")
        return listOfNotNull(some(Release.Album, "album"), short).joinToString(" · ")
    }

private val TAG = Regex("<[^>]*>")
private val ENTITY = Regex("&(#?[a-zA-Z0-9]{1,9});")
private val BLANK = Regex("\\s+")
private const val LAST_FM_LINK = "Read more on Last.fm"
private val NAMED = mapOf(
    "amp" to "&", "lt" to "<", "gt" to ">", "quot" to "\"", "apos" to "'", "nbsp" to " ", "ndash" to "–", "mdash" to "—", "hellip" to "…", "eacute" to "é",
)

internal fun plainText(html: String): String =
    ENTITY.replace(html.replace(TAG, " ")) { character(it.groupValues[1]) ?: it.value }
        .trim().replace(BLANK, " ").removeSuffix(LAST_FM_LINK).trim()

private fun character(name: String): String? {
    if (!name.startsWith("#")) return NAMED[name]
    val number = name.drop(1)
    val code = if (number.startsWith("x", true)) number.drop(1).toIntOrNull(16) else number.toIntOrNull()
    val isText = code != null && Character.isValidCodePoint(code) && code !in 0xD800..0xDFFF
    return if (isText) String(Character.toChars(code)) else null
}
