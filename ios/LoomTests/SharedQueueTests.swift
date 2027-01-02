import AVFoundation
import LoomCore
import Synchronization
import Testing
import UIKit

@testable import Loom

extension AppTests {
  /// "first" lasts 7.9 seconds and "second" 2.9.
  @MainActor
  final class SharedQueueTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let files: AccountFiles
    private let playback: Playback

    init() async throws {
      files = AccountFiles(
        UUID(), in: .temporaryDirectory.appending(component: UUID().uuidString))
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      playback = Playback(Settings(MemoryDefaults()))
    }

    isolated deinit {
      playback.use(nil, savedIn: nil)
      Task { [files] in await files.erase() }
      server.stop()
    }

    private var saved: SavedQueue { SavedQueue(files) }
    private var shared: SharedQueue { playback.shared }
    private var saves: [[String: String]] { server.requests(to: "savePlayQueue") }
    private var questions: Int { server.requests(to: "getPlayQueue").count }

    private nonisolated static func json(_ id: String, _ duration: Int) -> String {
      // They are heard on the Mac that runs the simulator.
      """
      {"id":"\(id)","title":"\(id)","duration":\(duration),"suffix":"flac",
      "replayGain":{"trackGain":-20}}
      """
    }

    private nonisolated static let album = [json("first", 8), json("second", 3)]
      .joined(separator: ",")

    private func songs() throws -> [Song] {
      try JSONDecoder().decode([Song].self, from: Data("[\(Self.album)]".utf8))
    }

    private func until(
      _ met: () -> Bool, sourceLocation: SourceLocation = #_sourceLocation
    ) async throws {
      let limit = ContinuousClock.now + .seconds(20)
      while !met() {
        try #require(
          ContinuousClock.now < limit, "It never happened", sourceLocation: sourceLocation)
        try await Task.sleep(for: .milliseconds(20))
      }
    }

    private func sounds(after seconds: TimeInterval = 0.2) -> Bool {
      playback.isPlaying && !playback.isWaiting && playback.position > seconds
    }

    private func open() { playback.use(client, savedIn: saved) }

    /// What was playing here the last time.
    private func leaveHere(_ songs: [Song], at position: TimeInterval) async {
      await saved.write(PlayQueue(songs))
      await saved.write(position, of: 0)
    }

    /// The desktop leaves "first" and "second" at some second of the first one.
    private func leaveElsewhere(
      at position: Int = 4, in seconds: TimeInterval = 60, after wait: TimeInterval = 0
    ) {
      let changed = Date.now.addingTimeInterval(seconds).ISO8601Format()
      server.answer("getPlayQueue") { _ in
        Thread.sleep(forTimeInterval: wait)
        return """
          "playQueue":{"current":"first","position":\(position * 1000),"changed":"\(changed)",
          "changedBy":"loom","entry":[\(Self.album)]}
          """
      }
    }

    private func removeHeadphones() {
      let gone = AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue
      NotificationCenter.default.post(
        name: AVAudioSession.routeChangeNotification, object: AVAudioSession.sharedInstance(),
        userInfo: [AVAudioSessionRouteChangeReasonKey: gone])
    }

    private func post(_ name: Notification.Name) {
      NotificationCenter.default.post(name: name, object: UIApplication.shared)
    }

    private func comeBack() { post(UIApplication.willEnterForegroundNotification) }

    // MARK: - Saving

    @Test func nothingIsSavedUntilSomethingPlays() async throws {
      await leaveHere(try songs(), at: 2)
      open()
      try await until { playback.current != nil && questions == 1 }
      removeHeadphones()
      post(UIApplication.didEnterBackgroundNotification)
      playback.pause()
      playback.seek(to: 5)
      playback.next()
      comeBack()
      try await until { questions == 2 }
      try await Task.sleep(for: .seconds(2))
      #expect(saves.isEmpty)
    }

    @Test func savesEachSongAndEachChange() async throws {
      open()
      playback.play(try songs())
      try await until { saves.count == 1 }
      #expect(saves.last?["current"] == "first" && saves.last?["id"] == "first,second")
      playback.next()
      try await until { saves.last?["current"] == "second" }
      let added = try songs()
      playback.edit { $0.addToQueue([added[0]]) }
      try await until { saves.last?["id"] == "first,second,first" }
    }

    @Test func savesAtOnceWherePaused() async throws {
      open()
      playback.play(try songs())
      try await until { sounds() }
      playback.seek(to: 4)
      removeHeadphones()
      try await until { !playback.isPlaying && !saves.isEmpty }
      #expect(abs((saves.last?["position"].flatMap(Int.init) ?? 0) - 4000) < 600)
      removeHeadphones()
      playback.pause()
      try await Task.sleep(for: .seconds(2))
      #expect(saves.count == 1)
    }

    @Test func savesTheEndOfTheQueue() async throws {
      open()
      playback.play(try songs(), from: 1)
      try await until { !playback.isPlaying }
      try await until { saves.last?["position"] == "0" }
      #expect(saves.last?["current"] == "second")
    }

    @Test func savesNowAndThenWhileAnAlbumPlays() async throws {
      let playback = Playback(Settings(MemoryDefaults()), keepEvery: .milliseconds(10))
      defer { playback.use(nil, savedIn: nil) }
      playback.use(client, savedIn: saved)
      playback.play(try songs())
      try await until { saves.count >= 4 }
      #expect(playback.isPlaying && playback.current?.id == "first")
    }

    // MARK: - Going on with the queue of another app

    @Test func goesOnFromTheSameSecondAndComesBack() async throws {
      leaveElsewhere()
      let own = try songs()[1]
      await leaveHere([own], at: 1)
      open()
      try await until { shared.offer != nil }
      #expect(playback.current == own && !playback.isPlaying && saves.isEmpty)
      playback.continueOffer()
      #expect(shared.offer == nil && playback.queue.items.count == 2)
      try await until { sounds(after: 4.1) }
      #expect(playback.current?.id == "first" && playback.position < 7)
      try await until { saves.last?["id"] == "first,second" }
      playback.pause()

      // It is still set aside the next time.
      open()
      try await until { shared.parked != nil }
      playback.returnToParked()
      #expect(shared.parked == nil && playback.current == own && playback.isPlaying)
      #expect(playback.position >= 1)
      try await until { saves.last?["id"] == "second" }
      playback.pause()
      let before = questions
      open()
      try await until { questions > before }
      #expect(shared.parked == nil)
    }

    @Test func aDismissedQueueComesBackOnlyIfItChanges() async throws {
      leaveElsewhere()
      open()
      try await until { shared.offer != nil }
      shared.dismissOffer()
      #expect(shared.offer == nil)
      try await until { files.holds("handover") }
      let before = questions
      open()
      try await until { questions > before }
      try await Task.sleep(for: .milliseconds(300))
      #expect(shared.offer == nil)
      leaveElsewhere(in: 120)
      comeBack()
      try await until { shared.offer != nil }
    }

    @Test func whatWasLeftBeforeTheLastUseIsNotOffered() async throws {
      open()
      playback.play(try songs())
      try await until { sounds() }
      playback.pause()
      leaveElsewhere(in: -60)
      let before = questions
      comeBack()
      try await until { questions > before }
      try await Task.sleep(for: .milliseconds(300))
      #expect(shared.offer == nil)
    }

    @Test func theSameQueueIsNotOffered() async throws {
      leaveElsewhere()
      await leaveHere(try songs(), at: 4)
      open()
      try await until { questions == 1 }
      try await Task.sleep(for: .milliseconds(300))
      #expect(shared.offer == nil)
    }

    @Test func nothingIsOfferedOverTheMusic() async throws {
      leaveElsewhere(after: 0.5)
      open()
      try await until { questions == 1 }
      playback.play(try songs())
      try await Task.sleep(for: .seconds(1))
      #expect(shared.offer == nil)
      comeBack()
      try await Task.sleep(for: .milliseconds(300))
      #expect(questions == 1)
    }

    @Test func playingSomethingElseTakesTheOfferAway() async throws {
      leaveElsewhere()
      open()
      try await until { shared.offer != nil }
      playback.play(try songs())
      #expect(shared.offer == nil)
    }

    @Test func aServerWithoutQueuesChangesNothing() async throws {
      server.refuse("getPlayQueue", code: 0)
      server.refuse("savePlayQueue", code: 0)
      open()
      try await until { questions == 1 }
      playback.play(try songs())
      try await until { sounds() }
      playback.pause()
      try await until { saves.count == 1 }
      #expect(shared.offer == nil && shared.parked == nil && playback.problem == nil)
    }

    @Test func anotherAccountHasItsOwnCards() async throws {
      leaveElsewhere()
      await leaveHere([try songs()[1]], at: 1)
      open()
      try await until { shared.offer != nil }
      playback.continueOffer()
      #expect(shared.parked != nil)
      playback.pause()
      leaveElsewhere(at: 1, in: 120)
      comeBack()
      try await until { shared.offer != nil }
      playback.use(nil, savedIn: nil)
      #expect(shared.offer == nil && shared.parked == nil)
    }
  }
}

extension AccountFiles {
  fileprivate nonisolated func holds(_ name: String) -> Bool {
    FileManager.default.fileExists(
      atPath: folder.appending(component: "\(name).json").path(percentEncoded: false))
  }
}
