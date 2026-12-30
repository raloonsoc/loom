import Foundation
import LoomCore
import Synchronization
import Testing

@testable import Loom

extension AppTests {
  @MainActor
  final class DownloadsTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let root = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let account = UUID()
    private let files: AccountFiles
    private let library: Library
    private let transfers: Transfers
    private let settings = Settings(MemoryDefaults())
    private let playback = Playback(Settings(MemoryDefaults()))

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      files = AccountFiles(account, in: root)
      library = Library(client, files)
      transfers = Transfers(.ephemeral, in: root)
      server.answer("getLyricsBySongId") { _ in
        #""lyricsList":{"structuredLyrics":[{"synced":true,"line":[{"start":0,"value":"La"}]}]}"#
      }
    }

    isolated deinit {
      playback.use(nil, savedIn: nil)
      server.stop()
      try? FileManager.default.removeItem(at: root)
    }

    /// As when the app opens.
    private func open(_ transfers: Transfers? = nil) async -> Downloads {
      let downloads = Downloads(
        client, files, transfers ?? self.transfers, Extras(library, Covers()), settings,
        account: account, in: root)
      await downloads.open()
      return downloads
    }

    private func song(_ id: String, _ suffix: String = "flac") throws -> Song {
      // They are heard on the Mac that runs the simulator.
      let json = """
        {"id":"\(id)","title":"\(id)","duration":3,"suffix":"\(suffix)",
        "replayGain":{"trackGain":-20}}
        """
      return try JSONDecoder().decode(Song.self, from: Data(json.utf8))
    }

    private func list(
      _ id: String, _ songs: [Song], _ kind: DownloadList.Kind = .album
    ) -> DownloadList {
      DownloadList(kind: kind, id: id, title: id, songs: songs)
    }

    private var onDisk: Set<String> {
      let folder = Downloads.folder(of: account, in: root).path(percentEncoded: false)
      return Set((try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? [])
    }

    private var asked: [String] { server.requests(to: "download").compactMap { $0["id"] } }

    private func until(
      _ met: () async -> Bool, sourceLocation: SourceLocation = #_sourceLocation
    ) async throws {
      let limit = ContinuousClock.now + .seconds(30)
      while await !met() {
        try #require(
          ContinuousClock.now < limit, "It never happened", sourceLocation: sourceLocation)
        try await Task.sleep(for: .milliseconds(20))
      }
    }

    // MARK: - Bringing them

    @Test func anAlbumComesWhole() async throws {
      let downloads = await open()
      let album = list("a", [try song("first"), try song("second")])
      await downloads.add(album)
      #expect(downloads.progress[album.key]?.total == 2)
      try await until { downloads.progress[album.key]?.isComplete == true }
      #expect(onDisk == ["first.flac", "second.flac"])
      let file = try #require(downloads.file(of: album.songs[1]))
      let original = try #require(
        Bundle(for: SampleServer.self).url(forResource: "second", withExtension: "flac"))
      #expect(try Data(contentsOf: file) == Data(contentsOf: original))
      #expect(downloads.bytes == downloads.progress[album.key]?.bytes)
    }

    @Test func aSongInTwoListsComesOnce() async throws {
      let downloads = await open()
      let (first, second) = (try song("first"), try song("second"))
      await downloads.add(list("a", [first, second]))
      await downloads.add(list("p", [second], .playlist))
      try await until { downloads.progress.values.allSatisfy(\.isComplete) }
      #expect(asked.sorted() == ["first", "second"])
    }

    /// Servers answer a refusal with a text and as if all was well.
    @Test func aRefusalIsNotKeptAsMusic() async throws {
      let downloads = await open()
      let album = list("a", [try song("refused"), try song("missing"), try song("second")])
      await downloads.add(album)
      try await until { downloads.failed.count == 2 && downloads.has(album.songs[2]) }
      #expect(onDisk == ["second.flac"])
      #expect(downloads.progress[album.key]?.done == 1)
      await downloads.open()
      try await until { asked.count == 5 }
    }

    @Test func lyricsComeToo() async throws {
      let downloads = await open()
      let first = try song("first")
      await downloads.add(first)
      try await until { await files.age(of: "lyrics-first") != nil }
      server.goDown(true)
      #expect(try await library.lyrics(of: first)?.lines.first?.text == "La")
    }

    // MARK: - Removing them

    @Test func removingAListKeepsWhatOthersHave() async throws {
      let downloads = await open()
      let (first, second) = (try song("first"), try song("second"))
      let album = list("a", [first, second])
      await downloads.add(album)
      await downloads.add(second)
      try await until { downloads.ready.count == 2 }
      await downloads.remove(album.key)
      #expect(onDisk == ["second.flac"])
      #expect(!downloads.has(first) && downloads.has(second))
      await downloads.removeSong("second")
      #expect(onDisk.isEmpty)
      #expect(downloads.wanted.lists.isEmpty)
    }

    @Test func whatIsOnItsWayStopsWhenItIsRemoved() async throws {
      let downloads = await open()
      let album = list("a", [try song("first"), try song("second")])
      await downloads.add(album)
      await downloads.remove(album.key)
      try await until { await transfers.pending(of: account).isEmpty }
      try await Task.sleep(for: .milliseconds(300))
      #expect(downloads.ready.isEmpty)
      await downloads.open()
      #expect(onDisk.isEmpty)
    }

    @Test func nothingIsKeptOfAForgottenAccount() async throws {
      let downloads = await open()
      await downloads.add(list("a", [try song("first"), try song("second")]))
      downloads.close()
      await transfers.cancel(account)
      await files.erase()
      try await Task.sleep(for: .milliseconds(300))
      #expect(!FileManager.default.fileExists(atPath: root.path() + "Accounts/\(account)"))
      #expect(onDisk.isEmpty)
    }

    // MARK: - Playlists

    @Test func aDownloadedPlaylistFollowsTheServer() async throws {
      let songs = Mutex(["first"])
      server.answer("getPlaylist") { _ in
        let songs = songs.withLock { $0 }
          .map { #"{"id":"\#($0)","title":"\#($0)","suffix":"flac"}"# }
        return #""playlist":{"id":"p","name":"Mix","entry":[\#(songs.joined(separator: ","))]}"#
      }
      let downloads = await open()
      let playlists = Playlists(client, files)
      playlists.onRead = { list in Task { await downloads.update(list) } }
      try await playlists.open("p")
      #expect(downloads.wanted.lists.isEmpty)
      await downloads.add(DownloadList(try #require(playlists.opened["p"])))
      try await until { onDisk == ["first.flac"] }
      songs.withLock { $0 = ["second"] }
      await downloads.catchUp(playlists)
      try await until { onDisk == ["second.flac"] && downloads.ready.count == 1 }
      await downloads.catchUp(playlists)
      #expect(server.requests(to: "getPlaylist").count == 2)
    }

    // MARK: - Using them

    @Test func theyAreStillThereTheNextTime() async throws {
      let album = list("a", [try song("first"), try song("second")])
      await open().add(album)
      try await until { onDisk.count == 2 }
      let downloads = await open(Transfers(.ephemeral, in: root))
      #expect(downloads.progress[album.key]?.isComplete == true)
      #expect(asked.count == 2)
    }

    @Test(arguments: [("second", "flac"), ("third", "opus")])
    func theyPlayWithoutTheServer(id: String, suffix: String) async throws {
      let downloads = await open()
      let song = try song(id, suffix)
      await downloads.add(song)
      try await until { downloads.has(song) }
      server.goDown(true)
      playback.use(client, savedIn: nil) { downloads.file(of: $0) }
      playback.play([song])
      try await until { playback.isPlaying && playback.position > 0.5 }
      #expect(server.requests(to: "stream").isEmpty)
    }

    @Test func aDamagedFileGivesWayToTheServer() async throws {
      let downloads = await open()
      let song = try song("second")
      await downloads.add(song)
      try await until { downloads.has(song) }
      try Data("damaged".utf8).write(to: try #require(downloads.file(of: song)))
      playback.use(client, savedIn: nil) { downloads.file(of: $0) }
      playback.play([song])
      try await until { playback.isPlaying && playback.position > 0.5 }
      #expect(!server.requests(to: "stream").isEmpty)
    }
  }
}
