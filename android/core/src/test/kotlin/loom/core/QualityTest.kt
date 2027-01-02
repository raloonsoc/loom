package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class QualityTest {
    private val flac = Song("1", suffix = "flac", bitDepth = 24, samplingRate = 96_000, bitRate = 2_800)
    private val mp3 = Song("2", suffix = "mp3", bitDepth = 16, samplingRate = 44_100, bitRate = 320)

    @Test
    fun `a song without loss says its depth and its rate`() {
        assertEquals("FLAC · 24-bit · 96 kHz", qualityOf(flac, "audio/flac"))
        assertEquals("FLAC · 16-bit · 44.1 kHz", qualityOf(flac.copy(bitDepth = 16, samplingRate = 44_100), "audio/flac"))
    }

    @Test
    fun `any other says how much it takes`() {
        assertEquals("MP3 · 320 kbps", qualityOf(mp3, "audio/mpeg"))
        assertEquals("Opus · 160 kbps", qualityOf(Song("3", suffix = "OPUS", bitRate = 160), "audio/opus"))
    }

    @Test
    fun `what the server does not say is left out`() {
        assertEquals("FLAC", qualityOf(flac.copy(bitDepth = 0, samplingRate = null), "audio/flac"))
        assertEquals("MP3", qualityOf(mp3.copy(bitRate = 0), "audio/mpeg"))
        assertNull(qualityOf(flac.copy(suffix = null), "audio/flac"))
        assertNull(qualityOf(flac.copy(suffix = "xyz"), "audio/flac"))
    }

    @Test
    fun `a song that the server turns into something else says nothing`() {
        assertNull(qualityOf(flac, "audio/opus"))
        assertNull(qualityOf(flac, "audio/mpeg"))
        assertNull(qualityOf(flac, "audio/something"))
    }

    @Test
    fun `before it sounds, the file is described unless it could hold several kinds`() {
        assertEquals("FLAC · 24-bit · 96 kHz", qualityOf(flac, null))
        assertNull(qualityOf(flac.copy(suffix = "m4a"), null))
    }

    @Test
    fun `what sounds tells apart the kinds that share a file`() {
        val file = Song("4", suffix = "m4a", bitDepth = 24, samplingRate = 48_000, bitRate = 256)
        assertEquals("AAC · 256 kbps", qualityOf(file, "audio/mp4a-latm"))
        assertEquals("ALAC · 24-bit · 48 kHz", qualityOf(file, "audio/alac"))
    }

    @Test
    fun `only what sounds proves that a song is Atmos`() {
        val file = Song("5", suffix = "eac3", bitDepth = 0, samplingRate = 48_000, bitRate = 787)
        assertNull(qualityOf(file, null))
        assertEquals("Dolby Atmos", qualityOf(file, "audio/eac3-joc"))
        assertEquals("Dolby Digital Plus · 787 kbps", qualityOf(file, "audio/eac3"))
        assertEquals("Dolby Atmos", qualityOf(file.copy(suffix = "m4a"), "audio/eac3-joc"))
        assertEquals("Dolby Digital · 640 kbps", qualityOf(file.copy(suffix = "ac3", bitRate = 640), "audio/ac3"))
    }

    @Test
    fun `a song is Dolby by its name or its type`() {
        val dolby = listOf("eac3" to null, "EC3" to null, "ac3" to "audio/ac3", "m4a" to "audio/eac3", "m4a" to "audio/vnd.dolby.dd-raw")
        for ((suffix, type) in dolby) assertTrue(Song("6", suffix = suffix, contentType = type).dolby, "$suffix $type")
        assertFalse(Song("7").dolby)
        assertFalse(Song("7", suffix = "m4a", contentType = "audio/mp4").dolby)
    }

    @Test
    fun `only a song above the limit is converted`() {
        // Ten seconds at 800 kbps.
        val song = Song("8", duration = 10, size = 1_000_000)
        assertEquals(0, song.conversion(limit = 0))
        assertEquals(320, song.conversion(limit = 320))
        assertEquals(0, song.conversion(limit = 800))
        assertEquals(0, song.conversion(limit = 1_000))
    }

    @Test
    fun `a song of unknown weight is converted`() {
        assertEquals(96, Song("9", duration = 10).conversion(limit = 96))
        assertEquals(96, Song("9", size = 1_000_000).conversion(limit = 96))
        assertEquals(96, Song("9", duration = 10, size = 0).conversion(limit = 96))
        assertEquals(0, Song("9").conversion(limit = 0))
    }

    @Test
    fun `a radio station has none`() {
        assertNull(qualityOf(flac.copy(stream = "https://radio.example/live"), "audio/flac"))
    }
}
