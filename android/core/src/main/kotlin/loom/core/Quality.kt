package loom.core

private enum class Codec(val label: String, val lossless: Boolean, val mime: String, vararg val suffixes: String) {
    Flac("FLAC", true, "audio/flac", "flac"),
    Alac("ALAC", true, "audio/alac", "alac", "m4a", "mp4"),
    Pcm("PCM", true, "audio/raw", "wav", "aif", "aiff"),
    Mp3("MP3", false, "audio/mpeg", "mp3"),
    Aac("AAC", false, "audio/mp4a-latm", "aac", "m4a", "mp4"),
    Vorbis("Vorbis", false, "audio/vorbis", "ogg", "oga"),
    Opus("Opus", false, "audio/opus", "opus", "ogg", "oga"),
}

/**
 * The quality of the file of [song], in the words of the desktop. [heard] is the type of what sounds, once it is known:
 * if it is not that of the file, the server has turned the song into something else and nothing true can be said.
 */
fun qualityOf(song: Song, heard: String?): String? {
    if (song.live) return null
    val codec = Codec.entries.filter { song.suffix?.lowercase() in it.suffixes && (heard == null || heard == it.mime) }.singleOrNull() ?: return null
    val details = if (codec.lossless) listOf(song.bitDepth.known()?.let { "$it-bit" }, song.samplingRate.known()?.let(::kilohertz))
    else listOf(song.bitRate.known()?.let { "$it kbps" })
    return (listOf(codec.label) + details.filterNotNull()).joinToString(" · ")
}

private fun Int?.known() = this?.takeIf { it > 0 }

private fun kilohertz(rate: Int): String {
    val tenths = rate % 1000 / 100
    return if (tenths == 0) "${rate / 1000} kHz" else "${rate / 1000}.$tenths kHz"
}
