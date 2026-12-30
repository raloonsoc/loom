import Testing

@testable import LoomCore

struct SectionsTests {
  /// The ones Android gives them.
  @Test(arguments: [("Rock", 9), ("Pop", 9), ("Música Urbana", 11), ("1990s", 8), ("", 0)])
  func aNameAlwaysHasTheSameColor(name: String, color: Int) {
    #expect(colorIndex(of: name, among: 12) == color)
  }
}
