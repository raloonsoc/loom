import Testing

@testable import LoomCore

struct CrossfadeTests {
  @Test func lastsWhatWasChosen() {
    #expect(Crossfade.length(chosen: 6, current: 200, next: 180) == 6)
    #expect(Crossfade.length(chosen: 0, current: 200, next: 180) == 0)
  }

  @Test func takesNoMoreThanAThirdOfTheShortestSong() {
    #expect(Crossfade.length(chosen: 12, current: 200, next: 30) == 10)
    #expect(Crossfade.length(chosen: 12, current: 15, next: 200) == 5)
  }

  @Test func ignoresUnknownDurations() {
    #expect(Crossfade.length(chosen: 6, current: nil, next: nil) == 6)
    #expect(Crossfade.length(chosen: 6, current: 0, next: 9) == 3)
    #expect(Crossfade.length(chosen: 6, current: .nan, next: .infinity) == 6)
  }

  @Test func startsAndEndsWithOneSong() {
    #expect(Crossfade.volumes(at: -1) == Crossfade.volumes(at: 0))
    #expect(Crossfade.volumes(at: 0).leaving == 1)
    #expect(Crossfade.volumes(at: 0).entering == 0)
    #expect(abs(Crossfade.volumes(at: 1).leaving) < 0.0001)
    #expect(Crossfade.volumes(at: 1).entering == 1)
    #expect(Crossfade.volumes(at: 2) == Crossfade.volumes(at: 1))
  }

  @Test func staysAsLoudAllTheWay() {
    for step in 0...20 {
      let (leaving, entering) = Crossfade.volumes(at: Double(step) / 20)
      #expect(abs(leaving * leaving + entering * entering - 1) < 0.0001)
    }
  }
}
