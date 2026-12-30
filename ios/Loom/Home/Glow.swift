import LoomCore
import SwiftUI

/// The page, lit at the top with the colors of the current song.
struct Glow: View {
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @Environment(\.colorScheme) private var scheme
  @State private var colors: CoverColors?

  var body: some View {
    let cover = playback.current?.coverArt
    ZStack {
      Color.page
      if let colors {
        lights(colors.all, on: scheme == .dark ? .dark : .light).id(colors.all)
          .transition(.opacity)
      }
    }
    .animation(.easeInOut(duration: 0.9), value: colors)
    .ignoresSafeArea()
    .accessibilityHidden(true)
    .task(id: cover) {
      let found: CoverColors? = if let cover { await covers.colors(cover) } else { nil }
      if !Task.isCancelled { colors = found }
    }
  }

  private func lights(_ colors: [RGB], on ground: Ground) -> some View {
    let left = ground.glow(colors[0]).color
    let right = ground.glow(colors[1]).color.opacity(0.85)
    return Canvas { context, size in
      Self.light(
        left, at: CGPoint(x: 0.12, y: 0), reach: CGSize(width: 0.86, height: 0.37), context, size)
      Self.light(
        right, at: CGPoint(x: 1, y: 0.34), reach: CGSize(width: 0.67, height: 0.34), context, size)
    }
  }

  /// The place and the reach are parts of the page.
  private static func light(
    _ color: Color, at center: CGPoint, reach: CGSize, _ context: GraphicsContext, _ size: CGSize
  ) {
    var place = context
    place.translateBy(x: center.x * size.width, y: center.y * size.height)
    place.scaleBy(x: reach.width * size.width, y: reach.height * size.height)
    place.fill(
      Path(ellipseIn: CGRect(x: -1, y: -1, width: 2, height: 2)),
      with: .radialGradient(
        Gradient(colors: [color, color.opacity(0)]), center: .zero, startRadius: 0, endRadius: 1))
  }
}
