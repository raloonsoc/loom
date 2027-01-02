import Foundation
import Testing

@testable import LoomCore

struct CoverColorsTests {
  /// Android checks the same file, so a cover gives the same accent on both.
  private struct Case: Decodable {
    let pixels: [String: Int]
    let colors: [String]
    let dark: String?
    let light: String?
    let darkMode: String
    let lightMode: String
  }

  private func color(_ hex: String) throws -> RGB { RGB(hex: try #require(UInt32(hex, radix: 16))) }

  @Test func eachCoverGivesTheAccentOfAndroid() throws {
    let file = URL(filePath: #filePath)
      .appending(path: "../../../../../android/core/src/test/resources/cover-accents.json")
    let cases = try JSONDecoder().decode([Case].self, from: Data(contentsOf: file.standardized))
    #expect(!cases.isEmpty)
    for one in cases {
      let pixels = try one.pixels.flatMap { Array(repeating: try color($0.key), count: $0.value) }
      let colors = try #require(CoverColors(pixels))
      #expect(colors.all == (try one.colors.map(color)), "\(one.pixels)")
      #expect(colors.accent(on: .dark) == (try one.dark.map(color)), "\(one.pixels)")
      #expect(colors.accent(on: .light) == (try one.light.map(color)), "\(one.pixels)")
      #expect(colors.modeAccent(on: .dark) == (try color(one.darkMode)), "\(one.pixels)")
      #expect(colors.modeAccent(on: .light) == (try color(one.lightMode)), "\(one.pixels)")
    }
  }

  @Test func anyAccentCanBeReadWhereItIsWritten() throws {
    let steps = Array(stride(from: 0, through: 255, by: 51))
    for ground in [Ground.dark, .light] {
      for red in steps {
        for green in steps {
          for blue in steps {
            let color = RGB(red: red, green: green, blue: blue)
            guard let accent = try #require(CoverColors([color])).accent(on: ground) else {
              continue
            }
            for surface in ground.surfaces + [ground.row(accent)] {
              #expect(accent.contrast(with: surface) >= 4.5, "\(color) on \(surface)")
            }
          }
        }
      }
    }
  }

  @Test func shuffleAndRepeatCanBeSeenBehindAnyCoverWhileItsColorsDrift() throws {
    let steps = Array(stride(from: 0, through: 255, by: 51))
    for ground in [Ground.dark, .light] {
      for red in steps {
        for green in steps {
          for blue in steps {
            let cover = try #require(CoverColors([RGB(red: red, green: green, blue: blue)]))
            let accent = cover.modeAccent(on: ground)
            for x in [0.1, 0.9] {
              for turn in stride(from: 0, to: 1, by: 0.1) {
                let under = cover.behind(x: x, y: 0.82, at: turn, shape: 0.46, on: ground)
                #expect(accent.contrast(with: under) >= 2.95, "\(cover.all[0]) on \(under)")
              }
            }
          }
        }
      }
    }
  }

  @Test func theGreenOfLoomCanBeReadWhereItIsWritten() {
    for ground in [Ground.dark, .light] {
      for surface in ground.surfaces + [ground.row(ground.green)] {
        #expect(ground.green.contrast(with: surface) >= 4.5, "\(surface)")
      }
    }
  }

  @Test func anEmptyPictureHasNoColors() { #expect(CoverColors([]) == nil) }
}
