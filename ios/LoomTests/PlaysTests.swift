import Foundation
import LoomCore
import Testing

@testable import Loom

extension AppTests {
  @MainActor
  final class PlaysTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let folder = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let files: AccountFiles
    private let plays: Plays
    private let now = Int(Date.now.timeIntervalSince1970 * 1000)

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      files = AccountFiles(UUID(), in: folder)
      plays = Plays(client, files)
      server.answer("scrobble") { _ in #""version":"1""# }
    }

    isolated deinit {
      server.stop()
      try? FileManager.default.removeItem(at: folder)
    }

    private func play(_ song: String, ago: Int = 0, done: Bool = true) -> PlayRecord {
      PlayRecord(
        song: song, title: "T\(song)", artist: "A", cover: nil, started: now - ago,
        listened: 60_000, done: done, length: 120_000, came: 1, ended: 2, again: 3)
    }

    private var told: [String] { server.requests(to: "scrobble").compactMap(\.["id"]) }

    @Test func whatIsHeardIsKept() async throws {
      let old = play("1", ago: 5000)
      let new = play("2", done: false)
      await plays.record(old)
      await plays.record(new)
      #expect(await plays.since(0) == [old, new])
      #expect(await plays.since(now - 1000) == [new])
      #expect(await plays.between(0, now) == [old])
      #expect(plays.changes == 2)
      #expect(await Plays(client, files).since(0) == [old, new])
      // Only what was heard for long enough is told, and only that counts for shuffling.
      #expect(told == ["1"])
      #expect(plays.heard == ["1": old.started])
    }

    @Test func whatCouldNotBeToldIsToldLater() async throws {
      server.goDown(true)
      await plays.record(play("1", ago: 2000))
      await plays.record(play("2"))
      server.goDown(false)
      let before = told.count
      let later = Plays(client, files)
      await later.open()
      #expect(Array(told.dropFirst(before)) == ["1", "2"])
      #expect(server.requests(to: "scrobble").last?["time"] == String(now))
      #expect(later.heard.count == 2)
      await later.open()
      #expect(told.count == before + 2)
    }

    @Test func aRefusalIsTriedLaterToo() async throws {
      server.refuse("scrobble")
      await plays.record(play("1"))
      server.refuse("scrobble", false)
      await plays.open()
      #expect(told == ["1", "1"])
    }

    /// It would block the rest forever.
    @Test func aSongThatIsGoneIsNotToldAgain() async throws {
      server.refuse("scrobble", code: 70)
      await plays.record(play("1"))
      server.refuse("scrobble", false)
      await plays.record(play("2"))
      #expect(told == ["1", "2"])
    }

    @Test func theServerKeepsACopy() async throws {
      let old = play("old", ago: 9000)
      server.history = [old]
      await plays.record(play("1"))
      await plays.open()
      #expect(await plays.since(0).map(\.song) == ["old", "1"])
      #expect(server.history?.map(\.song) == ["old", "1"])
      // What comes from the server was already told by whoever heard it.
      #expect(told == ["1"])
      let changes = plays.changes
      let again = Plays(client, files)
      await again.open()
      #expect(server.history?.count == 2)
      #expect(await again.since(0).count == 2 && plays.changes == changes)
    }

    @Test func aLostCopyIsMadeAgain() async throws {
      server.history = []
      await plays.record(play("1", ago: 1000))
      await plays.record(play("2"))
      await plays.open()
      #expect(server.history?.count == 2)
      server.history = []
      await Plays(client, files).open()
      #expect(server.history?.map(\.song) == ["1", "2"])
    }

    @Test func nothingIsWrittenAfterSigningOut() async throws {
      await plays.record(play("1"))
      await files.erase()
      await plays.record(play("2"))
      #expect(await plays.since(0).isEmpty)
      let isThere = FileManager.default.fileExists(
        atPath: files.folder.path(percentEncoded: false))
      #expect(!isThere)
    }
  }
}
