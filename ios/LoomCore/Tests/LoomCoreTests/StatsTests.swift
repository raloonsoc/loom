import Testing

@testable import LoomCore

struct StatsTests {
  private func play(
    _ song: String, album: String? = nil, artist: String? = nil, minutes: Int = 3,
    done: Bool = true, cover: String? = nil, at started: Int = 0
  ) -> PlayRecord {
    PlayRecord(
      song: song, title: "T\(song)", artist: artist.map { "N\($0)" }, artistId: artist,
      album: album.map { "A\($0)" }, albumId: album, cover: cover, started: started,
      listened: minutes * 60_000, done: done)
  }

  @Test func anyListeningAddsTimeAndOnlyWholeOnesArePlays() {
    let stats = Stats([play("1"), play("1", done: false), play("2", done: false)])
    #expect(stats.minutes == 9 && stats.plays == 1)
    #expect(stats.songs.map(\.id) == ["1"])
    #expect(stats.songs.first?.minutes == 6 && stats.songs.first?.plays == 1)
  }

  @Test func theMostPlayedComeFirst() {
    let stats = Stats([
      play("1", artist: "x"), play("2", artist: "y", minutes: 5), play("3", artist: "x"),
      play("3", artist: "x"),
    ])
    #expect(stats.songs.map(\.id) == ["3", "2", "1"])
    #expect(stats.artists.map(\.id) == ["x", "y"])
    #expect(stats.artists.first?.title == "Nx" && stats.artists.first?.subtitle == nil)
    #expect(stats.songs.first?.title == "T3" && stats.songs.first?.subtitle == "Nx")
  }

  @Test func thePartsOfAnAlbumAreOne() {
    let plays = [play("1", album: "b"), play("2", album: "a"), play("3", album: "c")]
    let stats = Stats(plays + [play("4", album: "c")]) { $0 == "b" ? "a" : $0 }
    #expect(stats.albums.map(\.id) == ["a", "c"])
    #expect(stats.albums.map(\.plays) == [2, 2])
  }

  @Test func onlyTenOfEachAndTheNameTheyHaveNow() {
    var plays = (1...12).map { play("\($0)", artist: "x", cover: "old") }
    var last = play("1", artist: "x", cover: "new", at: 5)
    last.title = "Now"
    plays.insert(last, at: 0)
    let stats = Stats(plays)
    #expect(stats.songs.count == 10)
    #expect(stats.songs.first?.title == "Now" && stats.songs.first?.cover == "new")
  }
}
