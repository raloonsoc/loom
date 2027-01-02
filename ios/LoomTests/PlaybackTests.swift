import AVFoundation
import LoomCore
import Testing

@testable import Loom

extension AppTests {
  /// "first" lasts 7.9 seconds and "second" 2.9. "third" is the second one in Opus.
  @MainActor
  final class PlaybackTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let folder = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let files: AccountFiles
    private let settings = Settings(MemoryDefaults())
    private let playback: Playback
    private let plays: Plays
    private let radio: String

    init() async throws {
      files = AccountFiles(UUID(), in: folder)
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      radio = "http://127.0.0.1:\(port)"
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      plays = Plays(client, files)
      playback = Playback(settings)
      playback.use(client, savedIn: saved, plays: plays)
    }

    isolated deinit {
      playback.use(nil, savedIn: nil)
      Task { [files] in await files.erase() }
      server.stop()
    }

    private var saved: SavedQueue { SavedQueue(files) }

    private func song(_ id: String, _ duration: Int, _ suffix: String = "flac") throws -> Song {
      // They are heard on the Mac that runs the simulator.
      let json = """
        {"id":"\(id)","title":"\(id)","duration":\(duration),"suffix":"\(suffix)",
        "replayGain":{"trackGain":-20}}
        """
      return try JSONDecoder().decode(Song.self, from: Data(json.utf8))
    }

    private func songs() throws -> [Song] { [try song("first", 8), try song("second", 3)] }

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

    private func sounds(after seconds: TimeInterval = 0.2) -> Bool {
      playback.isPlaying && !playback.isWaiting && playback.position > seconds
    }

    private func notify(_ name: Notification.Name, _ info: [String: UInt]) {
      NotificationCenter.default.post(
        name: name, object: AVAudioSession.sharedInstance(), userInfo: info)
    }

    private func call(
      _ type: AVAudioSession.InterruptionType, _ options: AVAudioSession.InterruptionOptions = []
    ) {
      notify(
        AVAudioSession.interruptionNotification,
        [
          AVAudioSessionInterruptionTypeKey: type.rawValue,
          AVAudioSessionInterruptionOptionKey: options.rawValue,
        ])
    }

    // MARK: - The queue

    @Test func theQueueGoesOnByItself() async throws {
      playback.play(try songs())
      try await until { sounds() }
      #expect(playback.current?.id == "first")
      playback.seek(to: 6)
      try await until { playback.current?.id == "second" && sounds() }
      #expect(playback.queue.cursor == 1)
      try await until { !playback.isPlaying }
      // It stays on the last song, ready to be heard again.
      #expect(playback.current?.id == "second" && playback.position == 0)
      playback.resume()
      try await until { sounds() }
    }

    @Test func aSongCanRepeat() async throws {
      playback.play(try songs(), from: 1)
      playback.cycleRepeat()
      playback.cycleRepeat()
      #expect(playback.queue.repeats == .one)
      try await until { sounds(after: 2) }
      try await until { playback.position < 1 }
      try await until { sounds() }
      #expect(playback.current?.id == "second")
    }

    @Test func nextAndPreviousMoveThroughTheQueue() async throws {
      playback.play(try songs())
      playback.next()
      #expect(playback.current?.id == "second")
      try await until { sounds() }
      playback.previous()
      #expect(playback.current?.id == "first")
      try await until { sounds() }
      playback.seek(to: 5)
      playback.previous()
      #expect(playback.current?.id == "first" && playback.position < 1)
      playback.pause()
      playback.next()
      #expect(playback.current?.id == "second" && !playback.isPlaying)
    }

    @Test func whatFollowsChangesWithTheQueue() async throws {
      playback.play(try songs())
      try await until { sounds() }
      let added = try song("first", 8)
      playback.edit { $0.playNext([added]) }
      playback.seek(to: 6.5)
      try await until { playback.queue.cursor == 1 }
      #expect(playback.current?.id == "first")
    }

    // MARK: - Interruptions

    @Test func aCallGivesTheSongBack() async throws {
      playback.play(try songs())
      try await until { sounds() }
      call(.began)
      try await until { !playback.isPlaying }
      let left = playback.position
      call(.ended, .shouldResume)
      try await until { sounds() }
      #expect(playback.current?.id == "first" && playback.position >= left - 0.1)
    }

    @Test func aCallDoesNotStartWhatWasPaused() async throws {
      playback.play(try songs())
      try await until { sounds() }
      playback.pause()
      call(.began)
      call(.ended, .shouldResume)
      try await Task.sleep(for: .milliseconds(300))
      #expect(!playback.isPlaying)
    }

    @Test func losingTheHeadphonesPauses() async throws {
      playback.play(try songs())
      try await until { sounds() }
      notify(
        AVAudioSession.routeChangeNotification,
        [
          AVAudioSessionRouteChangeReasonKey: AVAudioSession.RouteChangeReason
            .oldDeviceUnavailable.rawValue
        ])
      try await until { !playback.isPlaying }
    }

    // MARK: - Trouble

    @Test func goesOnWhenTheServerIsBack() async throws {
      server.goDown(true)
      playback.play(try songs())
      try await until { playback.trouble == .reconnecting }
      #expect(playback.isPlaying && playback.isWaiting)
      server.goDown(false)
      try await until { sounds() }
      #expect(playback.trouble == nil && playback.current?.id == "first")
    }

    @Test func aBadSongIsSkipped() async throws {
      server.goDown(false)
      playback.play([try song("broken", 5), try song("second", 3)])
      try await until { playback.current?.id == "second" && sounds() }
      #expect(playback.problem == "Couldn't play “broken”")
    }

    /// Servers call it "audio/opus", a name that AVFoundation does not know.
    @Test func opusSongsSound() async throws {
      playback.play([try song("third", 3, "opus")])
      try await until { playback.problem != nil || sounds() }
      #expect(playback.problem == nil)
    }

    // MARK: - Radio

    private func station(_ name: String = "jazz") throws -> Song {
      // They are heard on the Mac that runs the simulator.
      let json = """
        {"id":"station:1","title":"Jazz","stream":"\(radio)/live/\(name)",
        "replayGain":{"trackGain":-20}}
        """
      return try JSONDecoder().decode(Song.self, from: Data(json.utf8))
    }

    @Test(arguments: ["jazz", "jazz.pls", "jazz.m3u"])
    func aStationSounds(name: String) async throws {
      playback.play([try station(name)], source: "Radio")
      try await until { sounds(after: 1) }
      #expect(playback.duration == 0 && playback.problem == nil)
      #expect(server.requests(to: "scrobble").isEmpty)
      playback.seek(to: 60)
      #expect(playback.position < 30)
    }

    @Test(arguments: [SampleServer.Radio.closing, .silent])
    func aStationComesBack(after end: SampleServer.Radio) async throws {
      playback.play([try station()])
      try await until { sounds(after: 0.5) }
      server.radio(end)
      try await until { playback.trouble != nil }
      #expect(playback.isPlaying && playback.isWaiting)
      server.radio(.onAir)
      try await until { sounds() && playback.trouble == nil }
    }

    /// It goes on without its listeners.
    @Test func aPausedStationIsTunedInAgain() async throws {
      playback.play([try station()])
      try await until { sounds() }
      let before = server.listeners
      playback.pause()
      try await Task.sleep(for: .milliseconds(300))
      #expect(!playback.isPlaying && server.listeners == before)
      playback.resume()
      try await until { sounds() }
      #expect(server.listeners > before)
    }

    @Test func aStationSilencesTheSongAtOnce() async throws {
      playback.play(try songs())
      try await until { sounds() }
      playback.play([try station("jazz.pls")])
      #expect(!playback.player.isPlaying && playback.isWaiting)
      try await until { sounds() }
    }

    @Test func aStationAfterASongWaitsForItsTurn() async throws {
      playback.play([try song("second", 3), try station("jazz.pls")])
      try await until { sounds(after: 1) }
      #expect(server.listeners == 0)
      try await until { playback.current?.isLive == true && sounds(after: 0.5) }
    }

    @Test func onlyASongHasAPartPlayed() async throws {
      #expect(playback.part == nil)
      playback.play([try song("first", 8)])
      playback.seek(to: 4)
      try await until { playback.part.map { $0 > 0.4 && $0 < 0.9 } == true }
      playback.play([try station()])
      #expect(playback.part == nil)
    }

    /// The question would open one more connection to the station.
    @Test func nobodyAsksWhatAStationSoundsLike() async throws {
      playback.play([try station()])
      try await until { sounds(after: 1.5) }
      #expect(playback.player.hearing == nil && playback.fileQuality == nil)
    }

    // MARK: - Settings

    private func convertsFromAnywhere() {
      server.answer("getOpenSubsonicExtensions") { _ in
        #""openSubsonicExtensions":[{"name":"transcodeOffset","versions":[1]}]"#
      }
      playback.use(client, savedIn: nil, plays: plays)
    }

    private var streams: [[String: String]] { server.requests(to: "stream") }

    @Test func theCrossfadeChangesAtOnce() async throws {
      playback.play(try songs())
      try await until { sounds() }
      settings.crossfade = 2
      playback.seek(to: 5)
      try await until { playback.current?.id == "second" }
      #expect(playback.player.leaving != nil)
    }

    @Test func theVolumeChangesAtOnce() async throws {
      playback.play(try songs())
      try await until { sounds() }
      #expect(abs(playback.player.deck.volume - 0.1) < 0.01)
      settings.levelsVolume = false
      try await until { playback.player.deck.volume == 1 }
    }

    @Test func theNextSongHasTheNewQuality() async throws {
      playback.play(try songs())
      try await until { sounds() }
      #expect(streams.allSatisfy { $0["maxBitRate"] == nil })
      settings.wifiQuality = 128
      settings.mobileQuality = 128
      try await until { streams.contains { $0["id"] == "second" && $0["maxBitRate"] == "128" } }
      playback.seek(to: 6)
      try await until { playback.current?.id == "second" && sounds() }
      #expect(playback.problem == nil && !streams.contains { $0["maxBitRate"] == "0" })
    }

    private func convert() {
      settings.wifiQuality = 128
      settings.mobileQuality = 128
      convertsFromAnywhere()
    }

    @Test func aConvertedSongStartsAtAnySecond() async throws {
      convert()
      try await until { playback.startsAnywhere == true }
      playback.play(try songs())
      try await until { sounds() }
      #expect(playback.duration == 8)
      playback.seek(to: 5.4)
      #expect(abs(playback.position - 5) < 0.5)
      try await until { sounds(after: 5.5) }
      #expect(streams.contains { $0["id"] == "first" && $0["timeOffset"] == "5" })
      playback.seek(to: 0)
      try await until { sounds() && playback.position < 2 }
      playback.seek(to: 6)
      try await until { playback.current?.id == "second" && sounds() }
    }

    /// AVFoundation takes it for the end of the song.
    @Test func aConvertedSongGoesOnAfterACut() async throws {
      convert()
      try await until { playback.startsAnywhere == true }
      server.cutConverted(true)
      playback.play([try song("first", 12), try song("second", 3)])
      try await until { playback.trouble != nil }
      let left = playback.position
      #expect(playback.current?.id == "first" && left > 2)
      try await until { streams.contains { $0["timeOffset"] == String(Int(left)) } }
      try await until { sounds(after: left) }
      try await until { playback.current?.id == "second" }
    }

    /// Some servers cannot convert.
    @Test func theOriginalPlaysWhenItCannotBeConverted() async throws {
      settings.wifiQuality = 128
      settings.mobileQuality = 128
      playback.play([try song("broken", 5), try song("second", 3)])
      try await until { streams.contains { $0["id"] == "broken" && $0["maxBitRate"] == nil } }
    }

    // MARK: - Songs that the phone may not know how to play

    @Test(arguments: [("dolby", "Dolby Digital Plus"), ("atmos", "Dolby Atmos")])
    func aDolbySongPlaysFromItsFile(id: String, quality: String) async throws {
      playback.play([try song(id, 3, "eac3"), try song("second", 3)])
      try await until { sounds() && playback.player.heard != nil }
      #expect(playback.fileQuality == quality)
      playback.seek(to: 1.5)
      try await until { sounds(after: 1.6) }
      try await until { playback.current?.id == "second" && sounds() }
      #expect(playback.problem == nil && streams.allSatisfy { $0["format"] == nil })
    }

    @Test func aDolbySongPlaysFromAServerThatOnlySendsWholeFiles() async throws {
      server.sendParts(false)
      playback.play([try song("dolby", 3, "eac3")])
      try await until { sounds() }
      playback.seek(to: 1.5)
      try await until { sounds(after: 1.6) }
      #expect(playback.problem == nil && streams.allSatisfy { $0["format"] == nil })
    }

    /// Its name is the one that the server gave, and its content is of another kind.
    @Test func aDownloadedDolbySongPlays() async throws {
      let bundle = Bundle(for: SampleServer.self)
      let sample = try #require(bundle.url(forResource: "atmos", withExtension: "m4a"))
      let file = URL.temporaryDirectory.appending(component: "\(UUID().uuidString).eac3")
      try FileManager.default.copyItem(at: sample, to: file)
      defer { try? FileManager.default.removeItem(at: file) }
      playback.use(client, savedIn: nil, plays: plays) { _ in file }
      playback.play([try song("atmos", 3, "eac3")])
      try await until { sounds() && playback.player.heard != nil }
      #expect(playback.fileQuality == "Dolby Atmos" && streams.isEmpty)
    }

    @Test(arguments: ["flac", "eac3"])
    func whatThePhoneCannotPlayIsConvertedFromTheSameSecond(suffix: String) async throws {
      convertsFromAnywhere()
      try await until { playback.startsAnywhere == true }
      let queue = PlayQueue([try song("strange", 8, suffix), try song("second", 3)])
      playback.restore(Playback.Snapshot(queue: queue, position: 5))
      playback.resume()
      try await until { sounds(after: 5.2) }
      #expect(playback.current?.id == "strange" && playback.problem == nil)
      #expect(streams.last { $0["id"] == "strange" }?["timeOffset"] == "5")
      #expect(playback.fileQuality == nil)
      // The next time nobody waits for it to fail.
      let before = streams.count
      playback.play([try song("strange", 8, suffix)])
      try await until { sounds() }
      #expect(streams.dropFirst(before).allSatisfy { $0["format"] == "opus" })
    }

    @Test func aSongThatNobodyCanConvertIsSkipped() async throws {
      playback.play([try song("broken", 5, "eac3"), try song("second", 3)])
      try await until { playback.problem != nil }
      #expect(streams.count { $0["format"] != nil } >= 1)
      try await until { playback.current?.id == "second" && sounds() }
    }

    @Test func aLostConnectionConvertsNothing() async throws {
      server.goDown(true)
      playback.play([try song("dolby", 3, "eac3")])
      try await until { playback.trouble != nil }
      server.goDown(false)
      try await until { sounds() }
      #expect(streams.allSatisfy { $0["format"] == nil } && playback.problem == nil)
    }

    // MARK: - The quality of what is heard

    @Test func theFileThatIsHeardSaysItsQuality() async throws {
      playback.play([try song("first", 8)])
      #expect(playback.fileQuality == "FLAC")
      try await until { playback.player.heard != nil }
      #expect(playback.player.heard == .flac && playback.fileQuality == "FLAC")
    }

    @Test func aLighterCopySaysNothing() async throws {
      convert()
      try await until { playback.startsAnywhere == true }
      playback.play([try song("first", 8)])
      #expect(playback.fileQuality == nil)
      try await until { sounds() }
      #expect(playback.player.hearing == nil && playback.fileQuality == nil)
    }

    /// Some servers convert songs without being asked to.
    @Test func whatTheServerConvertsByItselfSaysNothing() async throws {
      playback.play([try song("third", 3)])
      try await until { playback.player.heard == .opus }
      #expect(playback.fileQuality == nil)
    }

    @Test func aDownloadedSongFollowsWhenThereIsNoConnection() async throws {
      let bundle = Bundle(for: SampleServer.self)
      let file = try #require(bundle.url(forResource: "second", withExtension: "flac"))
      settings.patience = 1
      server.goDown(true)
      playback.use(client, savedIn: nil, plays: plays) { $0.id == "second" ? file : nil }
      playback.play(try songs())
      try await until { playback.current?.id == "second" && sounds() }
      settings.skipsWhenOffline = false
      playback.previous()
      try await until { playback.trouble == .offline }
      #expect(playback.current?.id == "first")
    }

    // MARK: - What the server and the next start know

    @Test func theHistoryKnowsHowItWasHeard() async throws {
      playback.play(try songs())
      try await until { sounds(after: 1.5) }
      playback.next()
      try await until { sounds(after: 1) }
      playback.seek(to: 0)
      try await until { !playback.isPlaying }
      try await until { plays.changes >= 1 }
      let heard = await plays.since(0)
      #expect(heard.first?.song == "first" && heard.first?.done == false)
      #expect(heard.first?.came == Came.chosen.rawValue)
      #expect(heard.first?.ended == Left.skipped.rawValue)
    }

    @Test func theServerHearsAboutIt() async throws {
      playback.play(try songs())
      try await until { sounds(after: 5.2) }
      #expect(server.requests(to: "scrobble").map(\.["submission"]) == ["false"])
      playback.next()
      try await until { server.requests(to: "scrobble").count == 3 }
      let told = server.requests(to: "scrobble").dropFirst()
      #expect(told.contains { $0["id"] == "first" && $0["submission"] == "true" })
      #expect(told.contains { $0["id"] == "second" && $0["submission"] == "false" })
    }

    @Test func theQueueIsBackAfterRestarting() async throws {
      playback.play(try songs(), source: "Tests")
      try await until { sounds() }
      try await Task.sleep(for: .milliseconds(600))
      playback.seek(to: 4)
      playback.pause()
      try await Task.sleep(for: .milliseconds(300))
      let asked = server.requests(to: "stream").count
      let later = Playback(Settings(MemoryDefaults()))
      defer { later.use(nil, savedIn: nil) }
      later.use(client, savedIn: saved, plays: plays)
      try await until { later.current != nil }
      #expect(later.queue == playback.queue && abs(later.position - 4) < 0.5)
      #expect(!later.isPlaying)
      try await Task.sleep(for: .milliseconds(300))
      #expect(server.requests(to: "stream").count == asked)
      later.resume()
      try await until { later.position > 4.2 }
    }

    @Test func signingOutForgetsTheQueue() async throws {
      playback.play(try songs())
      try await Task.sleep(for: .milliseconds(600))
      #expect(await saved.read() != nil)
      playback.use(nil, savedIn: nil)
      await files.erase()
      #expect(playback.queue.isEmpty && !playback.isPlaying)
      try await Task.sleep(for: .milliseconds(600))
      #expect(await saved.read() == nil)
    }
  }
}
