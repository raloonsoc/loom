import Testing

@testable import LoomCore

struct StationsTests {
  @Test func knowsWhichAddressesAreLists() {
    for list in ["jazz.pls", "JAZZ.M3U?x=1", "jazz.m3u8#a"] {
      #expect(Stations.isList("https://a.example/\(list)"), "\(list)")
    }
    for stream in ["jazz", "live.mp3", "play?file=jazz.pls"] {
      #expect(!Stations.isList("https://a.example/\(stream)"), "\(stream)")
    }
  }

  @Test func findsTheFirstStreamOfAList() {
    let pls =
      "[playlist]\nNumberOfEntries=2\nTitle1=Jazz\nFile1=http://a.example/1\nFile2=http://a.example/2\n"
    #expect(Stations.firstStream(pls) == "http://a.example/1")
    let m3u = "#EXTM3U\r\n#EXTINF:-1,Jazz\r\nrtsp://a.example/1\r\nhttps://a.example/2\r\n"
    #expect(Stations.firstStream(m3u) == "https://a.example/2")
    #expect(Stations.firstStream("<html>Not found</html>") == nil)
  }
}
