package loom.core

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class StationsTest {
    @Test fun knowsWhichAddressesAreLists() {
        for (list in listOf("https://a.example/jazz.pls", "https://a.example/JAZZ.M3U?x=1", "https://a.example/jazz.m3u8#a")) assertTrue(Stations.isList(list), list)
        for (stream in listOf("https://a.example/jazz", "http://a.example:8000/live.mp3", "https://a.example/play?file=jazz.pls")) assertFalse(Stations.isList(stream), stream)
    }

    @Test fun findsTheFirstStreamOfAList() {
        assertEquals("http://a.example/1", Stations.firstStream("[playlist]\nNumberOfEntries=2\nTitle1=Jazz\nFile1=http://a.example/1\nFile2=http://a.example/2\n"))
        assertEquals("https://a.example/2", Stations.firstStream("#EXTM3U\r\n#EXTINF:-1,Jazz\r\nrtsp://a.example/1\r\nhttps://a.example/2\r\n"))
        assertNull(Stations.firstStream("<html>Not found</html>"))
    }
}
