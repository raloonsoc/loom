import LoomCore
import SwiftUI
import UIKit

extension CoverColors {
  nonisolated private static let side = 24

  /// The colors of all of them together, each one with the same weight.
  @concurrent static func of(_ images: [UIImage]) async -> CoverColors? {
    CoverColors(images.flatMap(pixels))
  }

  nonisolated private static func pixels(of image: UIImage) -> [RGB] {
    guard let picture = image.cgImage else { return [] }
    var pixels = [UInt8](repeating: 0, count: side * side * 4)
    let isDrawn = pixels.withUnsafeMutableBytes { bytes in
      let context = CGContext(
        data: bytes.baseAddress, width: side, height: side, bitsPerComponent: 8,
        bytesPerRow: side * 4, space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
      context?.draw(picture, in: CGRect(x: 0, y: 0, width: side, height: side))
      return context != nil
    }
    guard isDrawn else { return [] }
    return stride(from: 0, to: pixels.count, by: 4).map {
      RGB(red: Int(pixels[$0]), green: Int(pixels[$0 + 1]), blue: Int(pixels[$0 + 2]))
    }
  }
}

/// Marks what plays and what is on. It comes from the cover of the current song.
struct Accent: Equatable {
  let color: Color
  /// Behind the song that plays.
  let row: Color
  /// For what is on in the player, over the colors of the cover.
  let mode: Color

  /// While no cover gives one.
  static let loom = Accent(nil)

  init(_ cover: CoverColors?) {
    self.init(cover, light: Ground.light.page, dark: Ground.dark.page)
  }

  /// For another page on each theme.
  fileprivate init(_ cover: CoverColors?, light: RGB, dark: RGB) {
    let onLight = cover?.accent(on: .light, page: light) ?? Ground.light.green
    let onDark = cover?.accent(on: .dark, page: dark) ?? Ground.dark.green
    color = Color(light: onLight, dark: onDark)
    row = Color(
      light: Ground.light.row(onLight, on: light), dark: Ground.dark.row(onDark, on: dark))
    mode = Color(
      light: cover?.modeAccent(on: .light) ?? Ground.light.green,
      dark: cover?.modeAccent(on: .dark) ?? Ground.dark.green)
  }
}

/// A page with the tone of a cover, and the accent that can be read on it.
struct Tint: Equatable {
  let page: Color
  let accent: Accent

  init(_ cover: CoverColors?) { self.init(cover, song: cover) }

  /// With the accent of a `song` that is not of the cover.
  init(_ cover: CoverColors?, song: CoverColors?) {
    let light = cover?.page(on: .light) ?? Ground.light.page
    let dark = cover?.page(on: .dark) ?? Ground.dark.page
    page = Color(light: light, dark: dark)
    accent = Accent(song, light: light, dark: dark)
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
