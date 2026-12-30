import Testing

@testable import LoomCore

/// 240 and the gap take 10 seconds, after waiting for 2.
struct MarqueeTests {
  private func at(_ seconds: Double...) -> [Double] {
    seconds.map { Marquee.offset(after: $0, width: 240).rounded() }
  }

  @Test func itWaitsAndThenSlidesAtAnEvenPace() {
    #expect(at(0, 2, 3, 7) == [0, 0, 28, 140])
  }

  @Test func itStartsOverWhenItsCopyReachesThePlaceWhereItBegan() {
    #expect(at(11.9, 12, 14, 15) == [277, 0, 0, 28])
  }
}
