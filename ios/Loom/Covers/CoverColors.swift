import LoomCore
import SwiftUI
import UIKit

extension CoverColors {
  nonisolated private static let side = 24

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
    guard isDrawn else { return nil }
    return CoverColors(
      stride(from: 0, to: pixels.count, by: 4).map {
        RGB(red: Int(pixels[$0]), green: Int(pixels[$0 + 1]), blue: Int(pixels[$0 + 2]))
      })
  }
}

/// Marks what plays and what is on. It comes from the cover of the current song.
struct Accent: Equatable {
  let color: Color
  /// Behind the song that plays.
  let row: Color

  /// While no cover gives one.
  static let loom = Accent(nil)

  init(_ cover: CoverColors?) {
    let light = cover?.accent(on: .light) ?? Ground.light.green
    let dark = cover?.accent(on: .dark) ?? Ground.dark.green
    color = Color(light: light, dark: dark)
    row = Color(light: Ground.light.row(light), dark: Ground.dark.row(dark))
  }
}

extension EnvironmentValues {
  @Entry var accent = Accent.loom
}

/// Gives the accent to everything inside.
private struct CoverAccent: ViewModifier {
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @State private var accent = Accent.loom

  func body(content: Content) -> some View {
    let cover = playback.current?.coverArt
    content
      .environment(\.accent, accent)
      .tint(accent.color)
      .task(id: cover) {
        var colors: CoverColors?
        if let cover { colors = await covers.colors(cover) }
        // The accent of the cover before stays until this one is known.
        if Task.isCancelled { return }
        withAnimation(.easeInOut(duration: 0.9)) { accent = Accent(colors) }
      }
  }
}

extension View {
  func coverAccent() -> some View { modifier(CoverAccent()) }
}

extension RGB {
  var color: Color { Color(uiColor: UIColor(self)) }
}
