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
}
