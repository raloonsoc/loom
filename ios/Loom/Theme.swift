import LoomCore
import SwiftUI

/// The colors of the other Loom apps.
extension Color {
  static let page = Color(light: Ground.light.page, dark: Ground.dark.page)
  static let surface = Color(light: Ground.light.surface, dark: Ground.dark.surface)
  static let border = Color(light: 0xE4E4E4, dark: 0x26262B)
  static let muted = Color(light: Ground.light.muted, dark: Ground.dark.muted)
  static let heart = Color(light: 0xE0243C, dark: 0xFF4B5F)
  /// Of the logo, whatever plays.
  static let logo = Accent.loom.color
  static let danger = Color(light: 0xB91C1C, dark: 0xFCA5A5)

  init(rgb: UInt32) { self.init(uiColor: UIColor(RGB(hex: rgb))) }

  init(light: RGB, dark: RGB) {
    // SwiftUI may ask for it away from the main thread.
    self.init(
      uiColor: UIColor { @Sendable traits in
        UIColor(traits.userInterfaceStyle == .dark ? dark : light)
      })
  }

  private init(light: UInt32, dark: UInt32) {
    self.init(light: RGB(hex: light), dark: RGB(hex: dark))
  }
}

extension UIColor {
  nonisolated convenience init(_ color: RGB) {
    func part(_ value: Int) -> CGFloat { CGFloat(value) / 0xFF }
    self.init(
      red: part(color.red), green: part(color.green), blue: part(color.blue), alpha: 1)
  }
}
