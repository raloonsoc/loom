import LoomCore
import SwiftUI

/// The page, lit at the top with the colors of the current song.
struct Glow: View {
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @State private var colors: CoverColors?

  var body: some View {
    let cover = playback.current?.coverArt
    Lights(page: .page, colors: colors)
      .task(id: cover) {
        let found = await covers.colors(of: .cover(cover))
        if !Task.isCancelled { colors = found }
      }
  }
}

/// What gives its colors to a page.
enum ColorSource: Hashable {
  /// All of them together.
  case covers([String])
  /// A picture of the app.
  case picture(ImageResource)

  static func cover(_ id: String?) -> ColorSource { .covers([id].compactMap(\.self)) }
}

extension Covers {
  fileprivate func colors(of source: ColorSource) async -> CoverColors? {
    switch source {
    case .covers(let ids): await colors(ids)
    case .picture(let picture): await .of([UIImage(resource: picture)])
    }
  }
}

/// The page has the tone of a picture, and the accent of the current song can be read on it.
private struct LitPage: ViewModifier {
  let source: ColorSource
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @State private var colors: CoverColors?
  @State private var song: CoverColors?

  func body(content: Content) -> some View {
    let tint = Tint(colors, song: song)
    let cover = playback.current?.coverArt
    content
      .background { Lights(page: tint.page, colors: colors) }
      .environment(\.accent, tint.accent)
      .task(id: source) {
        let found = await covers.colors(of: source)
        if !Task.isCancelled { colors = found }
      }
      .task(id: cover) {
        let found = await covers.colors(of: .cover(cover))
        if !Task.isCancelled { song = found }
      }
  }
}

extension View {
  func lit(by source: ColorSource) -> some View { modifier(LitPage(source: source)) }
}

private struct Lights: View {
  let page: Color
  let colors: CoverColors?
  @Environment(\.colorScheme) private var scheme

  var body: some View {
    ZStack {
      page
      if let colors {
        lights(colors.all, on: scheme == .dark ? .dark : .light).id(colors.all)
          .transition(.opacity)
      }
    }
    .animation(.easeInOut(duration: 0.9), value: colors)
    .ignoresSafeArea()
    .accessibilityHidden(true)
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
