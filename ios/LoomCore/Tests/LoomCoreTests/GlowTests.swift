import Testing

@testable import LoomCore

/// The rules are the ones of the Android app.
struct GlowTests {
  private static let steps = Array(stride(from: 0, through: 255, by: 51))
  private static let colors = steps.flatMap { red in
    steps.flatMap { green in steps.map { RGB(red: red, green: green, blue: $0) } }
  }

  @Test(arguments: [Ground.dark, .light]) func theDateCanBeReadOverAnyCover(on ground: Ground) {
    for color in Self.colors {
      #expect(ground.muted.contrast(with: ground.glow(color)) >= 4.5, "\(color)")
    }
  }

  @Test(arguments: [Ground.dark, .light]) func theGlowHasTheColorOfTheCover(on ground: Ground) {
    let red = ground.glow(RGB(hex: 0xE02020))
    #expect(red != ground.page)
    #expect(red.red > red.blue + 25)
  }

  @Test(arguments: [Ground.dark, .light]) func aCoverLikeThePageDoesNotGlow(on ground: Ground) {
    #expect(ground.glow(ground.page) == ground.page)
  }

  @Test func whiteTextCanBeReadOnThePanelOfAnyCover() {
    for color in Self.colors {
      #expect(RGB(hex: 0xF5F5F7).contrast(with: color.panel) >= 7, "\(color)")
    }
    let red = RGB(hex: 0xE02020).panel
    #expect(red.red > red.blue)
  }
}
