import LoomCore
import SwiftUI
import Testing
import UIKit

@testable import Loom

struct ThemeTests {
  /// SwiftUI works out the colors away from the main thread while something moves.
  @Test @concurrent func theColorsAreKnownFromAnyThread() async {
    let color = await UIColor(Color.page)
    let dark = color.resolvedColor(with: UITraitCollection(userInterfaceStyle: .dark))
    let light = color.resolvedColor(with: UITraitCollection(userInterfaceStyle: .light))
    #expect(dark != light)
  }

  /// What is drawn in the middle of a heart that is on.
  @MainActor private func heart(in scheme: ColorScheme) throws -> RGB {
    let button = StarButton(isOn: true) {}.labelStyle(.iconOnly).buttonStyle(.plain)
      .environment(\.colorScheme, scheme)
    let image = try #require(ImageRenderer(content: button).cgImage)
    var pixel = [UInt8](repeating: 0, count: 4)
    let context = CGContext(
      data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
      space: CGColorSpaceCreateDeviceRGB(),
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    context?.draw(
      image,
      in: CGRect(
        x: -image.width / 2, y: -image.height / 2, width: image.width, height: image.height))
    return RGB(red: Int(pixel[0]), green: Int(pixel[1]), blue: Int(pixel[2]))
  }

  @Test(arguments: [ColorScheme.light, .dark])
  @MainActor func theHeartOfAFavoriteIsRed(in scheme: ColorScheme) throws {
    let color = try heart(in: scheme)
    #expect(color.red > 200 && color.green < 100 && color.blue < 120, "\(color)")
  }
}
