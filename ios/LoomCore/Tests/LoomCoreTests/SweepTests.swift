import Testing

@testable import LoomCore

struct SweepTests {
  // "Me tiene envuelto" with a pause before the last word.
  private let line = LyricLine(
    text: "Me tiene envuelto", start: 1000,
    words: [
      LyricWord(from: 0, to: 2, start: 1000, end: 1200),
      LyricWord(from: 3, to: 8, start: 1200, end: 2000),
      LyricWord(from: 9, to: 17, start: 2600, end: 3000),
    ])
  private var sweep: Sweep { Sweep(line, widths: (0..<17).map { $0 % 3 == 0 ? 4 : 12 }) }

  @Test func everyWordStartsOnTimeAndThePauseIsKept() {
    for (time, characters) in [(1000, 0), (1200, 3), (2000, 8), (2600, 9), (3000, 17)] {
      #expect(abs(sweep.at(Double(time)) - Double(characters)) < 0.01, "\(time)")
    }
  }

  @Test func itNeverGoesBackNorJumps() {
    let sweep = sweep
    var last = 0.0
    for time in 900...3100 {
      let now = sweep.at(Double(time))
      #expect(now >= last - 0.001 && now - last < 0.2, "\(time)")
      last = now
    }
  }

  @Test func wordsAtTheSameMomentDoNotBreakIt() {
    let words = [0, 2, 4].map { LyricWord(from: $0, to: $0 + 1, start: 100, end: 100) }
    let odd = Sweep(
      LyricLine(text: "a b c", start: 0, words: words), widths: [1, 1, 1, 1, 1])
    #expect(odd.at(50) == 0)
    #expect(odd.at(200) == 5)
    #expect(Sweep(LyricLine(text: "a"), widths: []).at(10) == 0)
  }

  @Test func theClockIsEvenAlthoughThePlayerIsNot() {
    let step = 8.333
    var clock = SmoothClock()
    var last = 0.0
    for i in 1...600 {
      let real = Double(i) * step
      // It answers every 250 ms, and not always equally late.
      let turn = Int(real / 250)
      let said = turn * 250 - (turn % 3 == 0 ? 12 : 0)
      let now = clock.at(frame: real, player: max(said, 0))
      if i > 1 { #expect(abs(now - last - step) < 1) }
      #expect(abs(now - real) < 40)
      last = now
    }
    #expect(clock.at(frame: 601 * step, player: 90_000) == 90_000)
  }

  @Test func theLastWordIsFinishedBeforeTheNextLineComes() {
    let lyrics = Lyrics(
      lines: [line, LyricLine(text: "Otra", start: 3000), LyricLine(text: "Y otra", start: 5000)],
      isSynced: true)
    #expect([2000, 2900, 3000, 4800, 4900].map(lyrics.lineShown) == [0, 0, 1, 1, 2])
  }

  @Test func theOtherLinesStayBehindLikeOnTheDesktop() {
    let strengths = (0..<6).map { Lyrics.strength(of: $0, whileSinging: 2) }
    #expect(strengths == [0.14, 0.2, 1, 0.2, 0.14, 0.1])
    #expect(Lyrics.strength(of: 0, whileSinging: -1) == 0.45)
  }
}
