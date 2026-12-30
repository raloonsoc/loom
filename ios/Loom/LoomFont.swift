import SwiftUI
import UIKit

/// Inter, the font of the other Loom apps, in the sizes of iOS.
enum LoomFont: String, CaseIterable {
  case regular = "Inter-Regular"
  case medium = "Inter-Medium"
  case semibold = "Inter-SemiBold"
  case bold = "Inter-Bold"
}

extension Font {
  /// Grows with the text size chosen in iOS.
  static func loom(_ style: TextStyle, _ weight: LoomFont = .regular) -> Font {
    custom(weight.rawValue, size: style.size, relativeTo: style)
  }

  /// For the sizes that iOS has no style for. It grows like the style.
  static func loom(
    _ size: CGFloat, relativeTo style: TextStyle, _ weight: LoomFont = .regular
  ) -> Font {
    custom(weight.rawValue, size: size, relativeTo: style)
  }

  /// Always of the same size, for what is drawn as a picture.
  static func loom(fixed size: CGFloat, _ weight: LoomFont) -> Font {
    custom(weight.rawValue, fixedSize: size)
  }
}

extension Font.TextStyle {
  /// In points, at the text size iOS comes with.
  fileprivate var size: CGFloat {
    switch self {
    case .largeTitle: 34
    case .title: 28
    case .title2: 22
    case .title3: 20
    case .callout: 16
    case .subheadline: 15
    case .footnote: 13
    case .caption: 12
    case .caption2: 11
    default: 17
    }
  }
}

extension UIFont {
  /// For what is measured before SwiftUI draws it.
  static func loom(_ size: CGFloat, _ weight: LoomFont) -> UIFont {
    UIFont(name: weight.rawValue, size: size) ?? .systemFont(ofSize: size)
  }

  /// Each digit takes the same room.
  var withEvenDigits: UIFont {
    let feature: [UIFontDescriptor.FeatureKey: Int] = [
      .type: kNumberSpacingType, .selector: kMonospacedNumbersSelector,
    ]
    return UIFont(
      descriptor: fontDescriptor.addingAttributes([.featureSettings: [feature]]), size: 0)
  }

  /// What iOS writes by itself: the titles of the pages, the tabs and the pickers.
  static func useLoomInBars() {
    func scaled(_ size: CGFloat, _ weight: LoomFont, _ style: TextStyle) -> UIFont {
      UIFontMetrics(forTextStyle: style).scaledFont(for: loom(size, weight))
    }
    let bar = UINavigationBar.appearance()
    bar.titleTextAttributes = [.font: scaled(17, .semibold, .headline)]
    bar.largeTitleTextAttributes = [.font: scaled(34, .bold, .largeTitle)]
    // The tabs and the pickers keep their size: iOS shows them larger while they are pressed.
    let tabs = UITabBarAppearance()
    for item in [
      tabs.stackedLayoutAppearance, tabs.inlineLayoutAppearance, tabs.compactInlineLayoutAppearance,
    ] {
      item.normal.titleTextAttributes = [.font: loom(10, .medium)]
      item.selected.titleTextAttributes = [.font: loom(10, .medium)]
    }
    UITabBar.appearance().standardAppearance = tabs
    let picker = UISegmentedControl.appearance()
    picker.setTitleTextAttributes([.font: loom(13, .medium)], for: .normal)
    picker.setTitleTextAttributes([.font: loom(13, .semibold)], for: .selected)
  }
}
