import SwiftUI

/// One of the icons of the other Loom apps. It grows with the text.
struct Icon: View {
  private let image: ImageResource
  @ScaledMetric private var size: CGFloat
  private let fixed: CGFloat?

  init(_ image: ImageResource, _ size: CGFloat = 22, relativeTo style: Font.TextStyle = .body) {
    self.image = image
    _size = ScaledMetric(wrappedValue: size, relativeTo: style)
    fixed = nil
  }

  /// Where there is no room to grow.
  init(_ image: ImageResource, fixed: CGFloat) {
    self.image = image
    _size = ScaledMetric(wrappedValue: fixed)
    self.fixed = fixed
  }

  var body: some View {
    Image(image).resizable().scaledToFit().frame(width: fixed ?? size, height: fixed ?? size)
      // What it means is said by the button or the text next to it.
      .accessibilityHidden(true)
  }
}

extension Label where Title == Text, Icon == Loom.Icon {
  init(_ title: LocalizedStringKey, icon: ImageResource, _ size: CGFloat = 20) {
    self.init {
      Text(title)
    } icon: {
      Loom.Icon(icon, size)
    }
  }
}
