import Foundation
import Testing

@testable import LoomCore

struct JoinTests {
  private let join = Join(
    leave: 100, enter: 20, drop: 15, length: 30, glide: 1.5, lead: 0.02, gainA: 0.5, gainB: 0.8)

  private func near(_ a: Double, _ b: Double) -> Bool { abs(a - b) < 0.001 }

  /// How loud the piece itself is next to the song it comes from.
  private func piece(_ at: Double, _ gain: Double) -> Double {
    pow(gain, min(max(at / join.glide, 0), 1))
  }

  @Test func nothingJumps() {
    for (a, b) in [(0.3, 0.45), (1, 1), (0.9, 0.2)] {
      let levels = join.levels(a, b)
      #expect(near(levels.first(at: 0), a))
      #expect(near(levels.second(at: 60), b))
      #expect(near(levels.inside(at: 0), levels.first(at: join.leave)))
      #expect(near(levels.inside(at: join.length), levels.second(at: join.enter)))
      #expect((0...300).allSatisfy { levels.inside(at: Double($0) / 10) <= 1 })
      // The first song keeps sounding the same while the piece changes underneath.
      for at in [0, 0.5, 1, 1.5] {
        #expect(near(levels.inside(at: at) * piece(at, join.gainA), levels.first(at: join.leave)))
      }
    }
  }

  @Test func onlyLoudSongsNeedToBeEased() {
    #expect(join.levels(0.3, 0.45).ahead == 0)
    #expect(join.levels(1, 1).ahead == 10)
  }
}
