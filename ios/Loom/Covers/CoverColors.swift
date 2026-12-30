import SwiftUI
import UIKit

/// Three colors of a cover that are common, vivid and unlike each other.
nonisolated struct CoverColors: Equatable, Sendable {
  struct RGB: Equatable, Sendable {
    let red: Int
    let green: Int
    let blue: Int

    var color: Color {
      Color(red: Double(red) / 255, green: Double(green) / 255, blue: Double(blue) / 255)
    }

    func distance(to other: RGB) -> Int {
      abs(red - other.red) + abs(green - other.green) + abs(blue - other.blue)
    }

    /// How far it is from grey, black and white.
    var vividness: Double {
      Double(max(red, green, blue) - min(red, green, blue)) / 255
    }
  }

  let all: [RGB]

  private static let side = 24
  private static let unlike = 70

  @concurrent static func of(_ image: UIImage) async -> CoverColors? {
    guard let picture = image.cgImage else { return nil }
    var pixels = [UInt8](repeating: 0, count: side * side * 4)
    let isDrawn = pixels.withUnsafeMutableBytes { bytes in
      let context = CGContext(
        data: bytes.baseAddress, width: side, height: side, bitsPerComponent: 8,
        bytesPerRow: side * 4, space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
      context?.draw(picture, in: CGRect(x: 0, y: 0, width: side, height: side))
      return context != nil
    }
    return isDrawn ? CoverColors(pixels: pixels) : nil
  }

  /// Four bytes for each pixel: red, green, blue and one that is not used.
  init?(pixels: [UInt8]) {
    let colors = stride(from: 0, to: pixels.count - 3, by: 4).map {
      RGB(red: Int(pixels[$0]), green: Int(pixels[$0 + 1]), blue: Int(pixels[$0 + 2]))
    }
    let groups = Dictionary(grouping: colors) {
      ($0.red >> 5) << 6 | ($0.green >> 5) << 3 | $0.blue >> 5
    }
    let ranked = groups.values
      .map { group in
        let count = group.count
        let average = RGB(
          red: group.reduce(0) { $0 + $1.red } / count,
          green: group.reduce(0) { $0 + $1.green } / count,
          blue: group.reduce(0) { $0 + $1.blue } / count)
        return (color: average, weight: Double(count) * (0.15 + average.vividness))
      }
      .sorted { $0.weight > $1.weight }.map(\.color)
    guard let first = ranked.first else { return nil }
    var chosen = [first]
    for color in ranked
    where chosen.count < 3 && chosen.allSatisfy({ $0.distance(to: color) > Self.unlike }) {
      chosen.append(color)
    }
    all = chosen + Array(repeating: first, count: 3 - chosen.count)
  }
}
