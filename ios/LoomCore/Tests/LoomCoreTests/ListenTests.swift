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
