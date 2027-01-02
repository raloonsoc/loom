package loom.core

private enum class Codec(val label: String, val lossless: Boolean, val mime: String, vararg val suffixes: String) {
    Flac("FLAC", true, "audio/flac", "flac"),
    Alac("ALAC", true, "audio/alac", "alac", "m4a", "mp4"),
    Pcm("PCM", true, "audio/raw", "wav", "aif", "aiff"),
    Mp3("MP3", false, "audio/mpeg", "mp3"),
    Aac("AAC", false, "audio/mp4a-latm", "aac", "m4a", "mp4"),
    Vorbis("Vorbis", false, "audio/vorbis", "ogg", "oga"),
    Opus("Opus", false, "audio/opus", "opus", "ogg", "oga"),
    DolbyDigital("Dolby Digital", false, "audio/ac3", "ac3", "m4a", "mp4"),
    DolbyDigitalPlus("Dolby Digital Plus", false, "audio/eac3", "eac3", "ec3", "m4a", "mp4"),
    DolbyAtmos("Dolby Atmos", false, "audio/eac3-joc", "eac3", "ec3", "m4a", "mp4"),
}

/**
 * The quality of the file of [song], in the words of the desktop. [heard] is the type of what sounds, once it is known:
 * if it is not that of the file, the server has turned the song into something else and nothing true can be said.
 */
fun qualityOf(song: Song, heard: String?): String? {
    if (song.live) return null
    val codec = Codec.entries.filter { song.suffix?.lowercase() in it.suffixes && (heard == null || heard == it.mime) }.singleOrNull() ?: return null
    // Its name says it all.
    if (codec == Codec.DolbyAtmos) return codec.label
    val details = if (codec.lossless) listOf(song.bitDepth.known()?.let { "$it-bit" }, song.samplingRate.known()?.let(::kilohertz))
    else listOf(song.bitRate.known()?.let { "$it kbps" })
    return (listOf(codec.label) + details.filterNotNull()).joinToString(" · ")
}

/**
 * The kilobits a second that the server has to convert this song to for it to stay within [limit], or 0 if its file already does
 * or there is no limit. The one of the iPhone is `conversion(of:)`.
 */
fun Song.conversion(limit: Int): Int {
    val size = size ?: 0
    // The server may not say enough to know.
    val kbps = if (size > 0 && duration > 0) size * 8 / duration / 1000 else Long.MAX_VALUE
    return if (limit > 0 && kbps > limit) limit else 0
}

/** It may not say so, as in an M4A file of a server that only looks at its name. */
val Song.dolby: Boolean
    get() {
        val type = contentType?.lowercase().orEmpty()
        return suffix?.lowercase() in setOf("ac3", "eac3", "ec3") || "ac3" in type || "dolby" in type
    }

private fun Int?.known() = this?.takeIf { it > 0 }

private fun kilohertz(rate: Int): String {
    val tenths = rate % 1000 / 100
    return if (tenths == 0) "${rate / 1000} kHz" else "${rate / 1000}.$tenths kHz"
}
