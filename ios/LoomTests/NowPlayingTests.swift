import LoomCore
import MediaPlayer
import Testing

@testable import Loom

extension AppTests {
  @MainActor
  final class NowPlayingTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let playback = Playback(Settings(MemoryDefaults()))
    private let covers = Covers(in: .temporaryDirectory.appending(component: UUID().uuidString))
    private let nowPlaying: NowPlaying

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      nowPlaying = NowPlaying(playback, covers)
      playback.use(client, savedIn: nil)
      covers.use(client, account: UUID())
    }

    isolated deinit {
      playback.use(nil, savedIn: nil)
      server.stop()
    }

    private var info: [String: Any] { MPNowPlayingInfoCenter.default().nowPlayingInfo ?? [:] }
    private var rate: Double? { info[MPNowPlayingInfoPropertyPlaybackRate] as? Double }

    /// What is shown next to what is true.
    private var state: String {
      let cover = info[MPMediaItemPropertyArtwork] == nil ? "no cover" : "cover"
      return """
        \(info[MPMediaItemPropertyTitle] ?? "nothing"), rate \(rate ?? -1), \(cover); really \
        \(playback.current?.title ?? "nothing"), playing \(playback.isPlaying), waiting \
        \(playback.isWaiting), trouble \(playback.trouble.map { "\($0)" } ?? "none")
        """
    }

    private func until(
      _ met: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation
    ) async throws {
      let start = ContinuousClock.now
      var past: [(state: String, since: Duration)] = []
      while !met() {
        let time = ContinuousClock.now - start
        if past.last?.state != state { past.append((state, time)) }
        try #require(
          time < .seconds(60),
          "It never happened: \(past.map { "\($0.since): \($0.state)" }.joined(separator: "\n"))",
          sourceLocation: sourceLocation)
        try await Task.sleep(for: .milliseconds(20))
      }
    }

    @Test func theLockScreenFollowsThePlayer() async throws {
      let songs = try JSONDecoder().decode(
        [Song].self,
        from: Data(
          """
          [{"id":"first","title":"One","artist":"Me","album":"Us","coverArt":"c","duration":8,
            "replayGain":{"trackGain":-20}},
           {"id":"second","title":"Two","duration":3,"replayGain":{"trackGain":-20}}]
          """.utf8))
      // The first song would be over before a slow machine sees it.
      playback.edit { _ in PlayQueue(songs, repeats: .one) }
      playback.play(songs)
      try await until { rate == 1 && info[MPMediaItemPropertyArtwork] != nil }
      #expect(info[MPMediaItemPropertyTitle] as? String == "One")
      #expect(info[MPMediaItemPropertyArtist] as? String == "Me")
      #expect(info[MPMediaItemPropertyAlbumTitle] as? String == "Us")
      let duration = try #require(info[MPMediaItemPropertyPlaybackDuration] as? Double)
      #expect(abs(duration - 8) < 0.1)
      playback.pause()
      try await until { rate == 0 }
      playback.seek(to: 5)
      try await until { info[MPNowPlayingInfoPropertyElapsedPlaybackTime] as? Double ?? 0 > 4.9 }
      playback.next()
      try await until { info[MPMediaItemPropertyTitle] as? String == "Two" }
      // It has no cover, and the one of the song before must not stay.
      #expect(info[MPMediaItemPropertyArtwork] == nil)
      playback.use(nil, savedIn: nil)
      try await until { info.isEmpty }
    }

    @Test func coversAreKeptUntilSigningOut() async throws {
      let account = UUID()
      let root = URL.temporaryDirectory.appending(component: UUID().uuidString)
      let covers = Covers(in: root)
      covers.use(client, account: account)
      #expect(await covers.image("c", .small) != nil)
      #expect(covers.readyImage("c", .small) != nil)
      server.goDown(true)
      let later = Covers(in: root)
      later.use(client, account: account)
      #expect(await later.image("c", .small) != nil)
      #expect(await later.image("other", .small) == nil)
      later.forget(account)
      later.use(nil, account: nil)
      #expect(await later.image("c", .small) == nil)
      let folder = root.appending(component: account.uuidString).path(percentEncoded: false)
      try await until { !FileManager.default.fileExists(atPath: folder) }
    }

    @Test func aCoverGivesItsColorsAndIsReadOnlyOnce() async throws {
      let covers = Covers(in: .temporaryDirectory.appending(component: UUID().uuidString))
      covers.use(client, account: UUID())
      let colors = try #require(await covers.colors("c"))
      server.goDown(true)
      #expect(await covers.colors("c") == colors)
      #expect(await covers.colors("other") == nil)
      covers.use(nil, account: nil)
      #expect(await covers.colors("c") == nil)
    }

    @Test func severalCoversGiveTheirColorsTogether() async throws {
      let covers = Covers(in: .temporaryDirectory.appending(component: UUID().uuidString))
      covers.use(client, account: UUID())
      let green = try #require(await covers.colors("green")).all[0]
      let blue = try #require(await covers.colors("blue")).all[0]
      #expect(green != blue)
      let both = try #require(await covers.colors(["green", "blue"]))
      #expect(both.all.contains(green) && both.all.contains(blue))
      // One that cannot be read does not leave the page without color.
      #expect(await covers.colors(["missing", "blue"])?.all[0] == blue)
      #expect(await covers.colors(["missing"]) == nil)
      #expect(await covers.colors([]) == nil)
    }
  }
}
