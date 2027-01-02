import AVFoundation
import Testing

@testable import Loom

extension AppTests {
  /// The samples are one continuous tone cut in two.
  @MainActor
  final class PlayerTests {
    enum Format: String, CaseIterable {
      case flac, mp3, opus

      /// Some MP3 files keep the silence that their encoder added.
      var allowedGap: Double { self == .flac ? 2 : 60 }
    }

    private static let firstLasts = 350_007.0 / 44_100
    private static let secondLasts = 130_000.0 / 44_100

    /// The tests are heard on the Mac that runs the simulator.
    private static let quiet: Float = 0.1

    private let server: SampleServer
    private let base: URL

    init() async throws {
      server = try SampleServer()
      base = try await server.start()
    }

    deinit { server.stop() }

    @Test(arguments: Format.allCases, [false, true])
    func consecutiveSongsLeaveNoGap(format: Format, isDownloaded: Bool) async throws {
      let (first, second) = try songs(format, isDownloaded: isDownloaded)
      let player = player([first, second])
      player.play(first)
      let firstStart = try await start(of: first, in: player)
      let secondStart = try await start(of: second, in: player)
      let gap = milliseconds(secondStart - firstStart - Self.firstLasts)
      #expect(gap < format.allowedGap)
      try await until { player.current == nil }
      #expect(!player.isPlaying)
    }

    @Test(arguments: Format.allCases, [false, true])
    func seekingLeavesNoGap(format: Format, isDownloaded: Bool) async throws {
      let (first, second) = try songs(format, isDownloaded: isDownloaded)
      let player = player([first, second])
      player.play(first)
      _ = try await start(of: first, in: player)
      // A slow computer needs a few seconds to get the next song.
      player.seek(to: 2)
      let firstStart = try await start(of: first, in: player, after: 2.2)
      let secondStart = try await start(of: second, in: player)
      let gap = milliseconds(secondStart - firstStart - Self.firstLasts)
      #expect(gap < format.allowedGap)
    }

    /// Like when a song is added to play next.
    @Test(arguments: Format.allCases)
    func changingWhatFollowsLeavesNoGap(format: Format) async throws {
      let (first, second) = try songs(format, isDownloaded: true)
      var following: Track? = first
      let player = Player { $0 == second ? nil : following }
      player.play(first)
      let firstStart = try await start(of: first, in: player, after: 2)
      following = second
      player.planNext()
      let secondStart = try await start(of: second, in: player)
      let gap = milliseconds(secondStart - firstStart - Self.firstLasts)
      #expect(gap < format.allowedGap)
    }

    @Test(arguments: Format.allCases)
    func changingWhatFollowsAtTheLastMomentLeavesTheSongAlone(format: Format) async throws {
      let (first, second) = try songs(format, isDownloaded: true)
      var following: Track? = first
      let player = Player { $0 == second ? nil : following }
      player.play(first)
      let firstStart = try await start(of: first, in: player, after: 6)
      following = second
      player.planNext()
      let stillStart = try await start(of: first, in: player, after: 7.5)
      #expect(milliseconds(stillStart - firstStart) < 2)
      let secondStart = try await start(of: second, in: player)
      #expect(secondStart - firstStart > Self.firstLasts - 0.002)
      try await until { player.current == nil }
    }

    @Test(arguments: Format.allCases)
    func seekingWhilePausedStaysPaused(format: Format) async throws {
      let (first, _) = try songs(format)
      let player = player([first])
      player.play(first)
      _ = try await start(of: first, in: player)
      player.pause()
      player.seek(to: 5)
      // The lock screen is told at once.
      #expect(player.position == 5)
      try await Task.sleep(for: .milliseconds(500))
      #expect(!player.isPlaying && abs(player.position - 5) < 0.01)
      player.resume()
      try await until { player.position > 5.3 }
      #expect(abs(try #require(player.duration) - Self.firstLasts) < 0.1)
    }

    @Test func pausingJustBeforeTheEndHoldsTheNextSong() async throws {
      let (first, second) = try songs(.flac)
      let player = player([first, second])
      player.play(first)
      _ = try await start(of: first, in: player)
      player.seek(to: 5.5)
      _ = try await start(of: first, in: player, after: 7.4)
      player.pause()
      try await Task.sleep(for: .seconds(1))
      #expect(player.current == first)
      #expect(!player.isPlaying)
      player.resume()
      let firstStart = try await start(of: first, in: player, after: 7.5)
      let secondStart = try await start(of: second, in: player)
      #expect(secondStart - firstStart > Self.firstLasts - 0.002)
    }

    @Test func whatFollowsCanChangeUntilTheEnd() async throws {
      let (first, second) = try songs(.flac)
      var following: Track? = first
      let player = Player { _ in following }
      player.play(first)
      _ = try await start(of: first, in: player)
      player.seek(to: 5.5)
      _ = try await start(of: first, in: player, after: 7.2)
      following = second
      player.planNext()
      try await until { player.current == second }
    }

    @Test(arguments: Format.allCases)
    func crossfadeOverlapsBothSongs(format: Format) async throws {
      let (first, second) = try songs(format)
      let player = player([first, second])
      player.crossfade = 0.8
      player.play(first)
      let firstEnd = try await start(of: first, in: player) + Self.firstLasts
      var began: TimeInterval?
      player.on = { event in
        if case .advanced = event { began = firstEnd - Self.now }
      }
      // The player and the test wait for the same busy thread, so both know late on a slow computer.
      try await until { firstEnd - Self.now <= player.crossfade }
      let due = firstEnd - Self.now
      try await until { player.leaving != nil }
      let leaving = try #require(player.leaving)
      let left = try #require(began)
      #expect(left < player.crossfade + 0.01 && left > due - 0.15)
      try await until { player.deck.volume > Self.quiet / 2 }
      #expect(leaving.volume < Self.quiet)
      let overlap = firstEnd - (try await start(of: second, in: player))
      #expect(overlap < left && overlap > left - 0.15)
      try await until { player.leaving == nil }
      #expect(player.deck.volume == Self.quiet)
    }

    @Test func mayPlayWithTheScreenLocked() {
      _ = player([])
      #expect(
        Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes") as? [String] == ["audio"])
      #expect(AVAudioSession.sharedInstance().category == .playback)
    }

    private func songs(
      _ format: Format, isDownloaded: Bool = false
    ) throws -> (Track, Track) {
      func track(_ name: String, _ duration: TimeInterval) throws -> Track {
        let url =
          isDownloaded
          ? try #require(
            Bundle(for: SampleServer.self)
              .url(forResource: name, withExtension: format.rawValue))
          : base.appending(queryItems: [
            .init(name: "id", value: name), .init(name: "format", value: format.rawValue),
          ])
        return Track(
          id: name, url: url, suffix: format.rawValue, duration: duration, volume: Self.quiet)
      }
      return (try track("first", Self.firstLasts), try track("second", Self.secondLasts))
    }

    private func player(_ songs: [Track]) -> Player {
      Player { song in
        songs.firstIndex(of: song).flatMap { $0 + 1 < songs.count ? songs[$0 + 1] : nil }
      }
    }

    /// By the clock of the device.
    private static var now: TimeInterval { CMClockGetTime(CMClockGetHostTimeClock()).seconds }

    private func milliseconds(_ gap: TimeInterval) -> Double { abs(gap) * 1000 }

    /// When the song would have begun if it had always played as it does now, by the clock of the device.
    private func start(
      of track: Track, in player: Player, after seconds: TimeInterval = 0.3
    ) async throws -> TimeInterval {
      try await until {
        player.current == track && player.deck.timeControlStatus == .playing
          && player.deck.currentTime().seconds > seconds
      }
      let timebase = try #require(player.deck.currentItem?.timebase)
      let clock = CMClockGetHostTimeClock()
      let now = CMClockGetTime(clock)
      return now.seconds - CMSyncConvertTime(now, from: clock, to: timebase).seconds
    }

    private func until(
      _ met: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation
    ) async throws {
      let limit = ContinuousClock.now + .seconds(60)
      while !met() {
        try #require(
          ContinuousClock.now < limit, "It never happened", sourceLocation: sourceLocation)
        try await Task.sleep(for: .milliseconds(20))
      }
    }
  }
}
