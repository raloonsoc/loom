import Testing

@testable import LoomCore

struct ListenTests {
  private let start = ContinuousClock.now

  private func heard(_ seconds: Double, of duration: Int) -> Bool {
    var listen = Listen(Song(id: "1", duration: duration), startedAt: 0)
    listen.running(true, at: start)
    return listen.isComplete(at: start + .seconds(seconds))
  }

  @Test func halfASongCounts() {
    #expect(!heard(99, of: 200))
    #expect(heard(100, of: 200))
  }

  @Test func fourMinutesAreEnoughForAnyLength() {
    #expect(!heard(239, of: 3600))
    #expect(heard(240, of: 3600))
  }

  @Test func lessThanFiveSecondsNeverCounts() {
    #expect(!heard(4, of: 6))
    #expect(!heard(4, of: 0))
    #expect(heard(5, of: 6))
  }

  @Test func onlyTheTimeItSoundsCounts() {
    var listen = Listen(Song(id: "1", duration: 20), startedAt: 0)
    listen.running(true, at: start)
    listen.running(true, at: start + .seconds(2))
    listen.running(false, at: start + .seconds(6))
    listen.running(false, at: start + .seconds(50))
    #expect(!listen.isComplete(at: start + .seconds(60)))
    listen.running(true, at: start + .seconds(60))
    #expect(!listen.isComplete(at: start + .seconds(63)))
    #expect(listen.isComplete(at: start + .seconds(64)))
  }

  private func record(
    after seconds: Double, _ left: Left, of duration: Int = 200, came: Came = .next
  ) -> PlayRecord? {
    var listen = Listen(Song(id: "1", duration: duration), startedAt: 7, came: came)
    listen.running(true, at: start)
    return listen.record(left, at: start + .seconds(seconds))
  }

  @Test func whatWasHeardIsWrittenDown() throws {
    let play = try #require(record(after: 100.5, .changed, came: .chosen))
    #expect(play.song == "1" && play.started == 7)
    #expect(play.listened == 100_500 && play.length == 200_000 && play.done)
    #expect(play.came == Came.chosen.rawValue && play.ended == Left.changed.rawValue)
    #expect(record(after: 99, .finished)?.done == false)
  }

  @Test func aSongTakenOffAtOnceSaysSomething() {
    #expect(record(after: 1.5, .skipped) != nil)
    #expect(record(after: 0.9, .skipped) == nil)
    // It was only passed over on the way to another.
    #expect(record(after: 4.9, .changed) == nil)
    #expect(record(after: 5, .changed) != nil)
  }

  @Test func startingAgainCounts() {
    var listen = Listen(Song(id: "1", duration: 200), startedAt: 0)
    listen.running(true, at: start)
    listen.restarted(at: start + .seconds(30))
    #expect(listen.record(.finished, at: start + .seconds(60))?.again == 1)
    listen.restarted(at: start + .seconds(70))
    // The first press only started the song again on the way to the one before.
    listen.notRestarted(at: start + .seconds(74))
    #expect(listen.again == 1)
    listen.notRestarted(at: start + .seconds(76))
    #expect(listen.again == 1)
  }

  @Test func loudSongsAreTurnedDown() {
    func volume(_ gain: Double?) -> Float {
      Song(id: "1", replayGain: gain.map { ReplayGain(trackGain: $0) }).volume
    }
    #expect(volume(nil) == 1)
    #expect(volume(6) == 1)
    #expect(abs(volume(-6) - 0.501) < 0.001)
    #expect(volume(-60) == 0.05)
  }
}
