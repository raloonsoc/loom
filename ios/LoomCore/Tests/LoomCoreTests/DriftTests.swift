import Testing

@testable import LoomCore

struct DriftTests {
  @Test(arguments: zip(Drift.colors, [(0.15, 0.1), (0.85, 0.25), (0.5, 0.85)]))
  func everyColorTravelsAFifthOfTheScreenEachWay(color: Int, rest: (Double, Double)) throws {
    let places = (0..<100).map { Drift.center(of: color, at: Double($0) / 100) }
    for (middle, along) in [(rest.0, places.map(\.x)), (rest.1, places.map(\.y))] {
      #expect(try #require(along.max()) - middle >= 0.2)
      #expect(try middle - #require(along.min()) >= 0.2)
    }
  }

  @Test func aTurnTakesAsLongAsOnTheDesktopAndStartsOverWithoutAJump() {
    #expect(Drift.period == 30)
    for color in Drift.colors {
      let (start, end) = (Drift.center(of: color, at: 0), Drift.center(of: color, at: 1))
      #expect(abs(start.x - end.x) < 1e-9)
      #expect(abs(start.y - end.y) < 1e-9)
    }
  }
}
