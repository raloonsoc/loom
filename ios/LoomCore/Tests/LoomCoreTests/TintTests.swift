import Testing

@testable import LoomCore

/// The page of an album, that has the tone of its cover. The rules are the ones of the Android app.
struct TintTests {
  private static let steps = Array(stride(from: 0, through: 255, by: 51))
  private static let tones = steps.flatMap { red in
    steps.flatMap { green in steps.map { RGB(red: red, green: green, blue: $0) } }
  }

  private func colors(_ tones: RGB...) throws -> CoverColors {
    // The most common goes first.
    let pixels = tones.enumerated().flatMap { place, tone in
      Array(repeating: tone, count: place == 0 ? 100 : 1)
    }
    return try #require(CoverColors(pixels))
  }

  @Test(arguments: [Ground.dark, .light]) func everythingCanBeReadOnIt(on ground: Ground) throws {
    for tone in Self.tones {
      for other in [tone, RGB(hex: 0xFFE600), RGB(hex: 0x283CC8)] {
        let colors = try colors(tone, other)
        let page = colors.page(on: ground)
        let accent = colors.accent(on: ground, page: page) ?? ground.green
        #expect(ground.muted.contrast(with: page) >= 4.5, "\(tone) \(other)")
        #expect(accent.contrast(with: ground.row(accent, on: page)) >= 4.5, "\(tone) \(other)")
      }
    }
  }

  @Test(arguments: [Ground.dark, .light]) func aVividCoverIsSeenInIt(on ground: Ground) throws {
    for tone in [RGB(hex: 0xE84A1B), RGB(hex: 0x283CC8), RGB(hex: 0x14A05A)] {
      let page = try colors(tone).page(on: ground)
      let far =
        abs(page.red - ground.page.red) + abs(page.green - ground.page.green)
        + abs(page.blue - ground.page.blue)
      #expect(far >= 20, "\(tone)")
    }
  }
}
