import SwiftUI

/// The colors of the other Loom apps.
extension Color {
  static let page = Color(light: 0xF7F6F3, dark: 0x0D0D0F)
  static let surface = Color(light: 0xFFFFFF, dark: 0x17171A)
  static let border = Color(light: 0xE4E4E4, dark: 0x26262B)
  static let muted = Color(light: 0x5F5F66, dark: 0xA8A8B1)
  static let heart = Color(light: 0xE0243C, dark: 0xFF4B5F)
  static let danger = Color(light: 0xB91C1C, dark: 0xFCA5A5)

  init(rgb: UInt32) { self.init(uiColor: UIColor(rgb: rgb)) }

  private init(light: UInt32, dark: UInt32) {
    self.init(
      uiColor: UIColor { traits in
        UIColor(rgb: traits.userInterfaceStyle == .dark ? dark : light)
      })
  }
}

extension UIColor {
  fileprivate convenience init(rgb: UInt32) {
    func part(_ shift: UInt32) -> CGFloat { CGFloat((rgb >> shift) & 0xFF) / 0xFF }
    self.init(red: part(16), green: part(8), blue: part(0), alpha: 1)
  }
}
