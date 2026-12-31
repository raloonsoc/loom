import Testing

@testable import LoomCore

struct PlaylistOrderTests {
  private let lists = [
    Playlist(id: "1", name: "zeta", changed: "2026-01-02T00:00:00Z"),
    Playlist(id: "2", name: "Árbol", changed: "2026-03-01T00:00:00Z"),
    Playlist(id: "3", name: "Beta"),
  ]

  private func ids(_ order: PlaylistOrder) -> String { order.arrange(lists).map(\.id).joined() }

  @Test func byName() { #expect(ids(PlaylistOrder()) == "231") }

  @Test func byDate() { #expect(ids(PlaylistOrder(sort: .recent)) == "213") }

  @Test func byHandWithNewAndDeletedOnes() {
    #expect(ids(PlaylistOrder(sort: .custom, custom: ["1", "gone", "2"])) == "312")
  }

  private func song(_ id: String, _ album: String?, hasCover: Bool = true) -> Song {
    Song(id: id, albumId: album, coverArt: hasCover ? "c\(id)" : nil)
  }

  @Test func aPlaylistWithoutCoverHasThoseOfItsSongs() {
    let songs = [
      song("1", "a"), song("2", "a"), song("3", "b"), song("4", "c", hasCover: false),
      song("5", nil), song("6", "d"), song("7", "e"),
    ]
    #expect(Playlist(id: "p", coverArt: "mine").pictures(songs) == ["mine"])
    #expect(Playlist(id: "p").pictures(songs) == ["c1", "c3", "c5", "c6"])
    // Three would leave a hole.
    #expect(Playlist(id: "p").pictures(Array(songs.prefix(5))) == ["c1"])
    #expect(Playlist(id: "p").pictures([]) == [])
  }
}
