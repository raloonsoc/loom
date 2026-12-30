import Foundation
import Testing

@testable import LoomCore

struct DownloadsTests {
  private func song(_ id: String, _ suffix: String? = "flac") -> Song {
    var song = Song(id: id)
    song.suffix = suffix
    return song
  }

  private func list(_ id: String, _ songs: String...) -> DownloadList {
    DownloadList(kind: .playlist, id: id, title: id, songs: songs.map { song($0) })
  }

  @Test func aSongOfTwoListsIsWantedOnce() {
    var wanted = WantedDownloads()
    wanted.put(list("1", "a", "b", "a"))
    wanted.put(list("2", "b", "c"))
    #expect(Set(wanted.songs.keys) == ["a", "b", "c"])
    #expect(wanted.lists.map(\.id) == ["2", "1"])
  }

  @Test func aSongStaysWhileAnotherListWantsIt() {
    var wanted = WantedDownloads()
    wanted.put(list("1", "a", "b"))
    wanted.put(list("2", "b", "c"))
    wanted.remove(.init(kind: .playlist, id: "2"))
    #expect(Set(wanted.songs.keys) == ["a", "b"])
    wanted.remove(.init(kind: .album, id: "1"))
    #expect(Set(wanted.songs.keys) == ["a", "b"])
  }

  @Test func aListThatChangesKeepsItsPlace() {
    var wanted = WantedDownloads()
    wanted.put(list("1", "a"))
    wanted.put(list("2", "b"))
    wanted.put(list("1", "a", "c"))
    #expect(wanted.lists.map(\.id) == ["2", "1"])
    #expect(Set(wanted.songs.keys) == ["a", "b", "c"])
  }

  @Test func looseSongsAreOneList() {
    var wanted = WantedDownloads()
    wanted.put(song("a"))
    wanted.put(song("b"))
    wanted.put(song("a"))
    #expect(wanted.lists.map(\.kind) == [.songs])
    #expect(wanted.lists[0].songs.map(\.id) == ["b", "a"])
    wanted.removeSong("b")
    #expect(wanted.lists[0].songs.map(\.id) == ["a"])
    wanted.removeSong("a")
    #expect(wanted.lists.isEmpty)
  }

  @Test func progressCountsEachSongOnce() {
    let list = list("1", "a", "b", "a")
    let some = list.progress(["a": 10, "z": 5])
    #expect(some.done == 1 && some.total == 2 && some.bytes == 10 && !some.isComplete)
    #expect(list.progress(["a": 10, "b": 1]).isComplete)
    #expect(!self.list("2").progress([:]).isComplete)
  }

  @Test(arguments: [
    ("ab-1", "FLAC", "ab%2D1.flac"), ("../x", "mp3", "%2E%2E%2Fx.mp3"), ("a", nil, "a"),
    ("a", "m/p", "a"),
  ])
  func filesNeverLeaveTheirFolder(id: String, suffix: String?, name: String) {
    #expect(song(id, suffix).fileName == name)
  }

  @Test func itIsKeptForTheNextTime() throws {
    var wanted = WantedDownloads()
    wanted.put(list("1", "a"))
    let kept = try JSONEncoder().encode(wanted)
    #expect(try JSONDecoder().decode(WantedDownloads.self, from: kept) == wanted)
  }
}
