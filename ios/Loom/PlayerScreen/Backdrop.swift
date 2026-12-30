import SwiftUI

/// The colors of the cover, drifting slowly while the music plays.
struct Backdrop: View {
  let cover: String?
  let isMoving: Bool
  @Environment(Covers.self) private var covers
  @Environment(\.colorScheme) private var scheme
  @Environment(\.accessibilityReduceMotion) private var isStill
  @State private var colors: CoverColors?
  @State private var clock = Clock()

  /// Counts only the time it moves, so nothing jumps after a pause.
  private final class Clock {
    private var last: Date?
    private var passed: TimeInterval = 0

    func turn(at now: Date, isMoving: Bool) -> Double {
      if let last, isMoving { passed += min(max(now.timeIntervalSince(last), 0), 1) }
      last = now
      return passed.truncatingRemainder(dividingBy: Backdrop.period) / Backdrop.period
    }
  }

  var body: some View {
    let moves = isMoving && !isStill
    TimelineView(.animation(minimumInterval: Self.frame, paused: !moves)) { time in
      let turn = clock.turn(at: time.date, isMoving: moves)
      ZStack {
        Color.page
        if let colors {
          glow(colors, turn).id(cover).transition(.opacity)
        }
      }
    }
    .animation(.easeInOut(duration: 0.9), value: colors)
    .ignoresSafeArea()
    .accessibilityHidden(true)
    .task(id: cover) {
      guard let cover, let image = await covers.image(cover, .small) else {
        colors = nil
        return
      }
      colors = await CoverColors.of(image)
    }
  }

  private func glow(_ colors: CoverColors, _ turn: Double) -> some View {
    let isDark = scheme == .dark
    return Canvas { context, size in
      let whole = Path(CGRect(origin: .zero, size: size))
      context.fill(whole, with: .color(colors.all[0].color.opacity(isDark ? 0.36 : 0.24)))
      let radius = max(size.width, size.height) * 0.52
      for (i, anchor) in Self.anchors.enumerated() {
        let angle = (turn + Double(i) / 3) * 2 * .pi
        let center = CGPoint(
          x: (anchor.x + 0.12 * sin(angle)) * size.width,
          y: (anchor.y + 0.09 * cos(angle)) * size.height)
        let color = colors.all[i].color
        let strength = (isDark ? 0.42 : 0.4) * (i == 1 ? 0.75 : 1)
        let gradient = Gradient(stops: [
          .init(color: color.opacity(strength), location: 0),
          .init(color: color.opacity(strength * 0.62), location: 0.35),
          .init(color: color.opacity(strength * 0.17), location: 0.7),
          .init(color: color.opacity(0), location: 1),
        ])
        context.fill(
          whole,
          with: .radialGradient(gradient, center: center, startRadius: 0, endRadius: radius))
      }
      // Keeps white text readable over bright covers.
      if isDark { context.fill(whole, with: .color(Color.page.opacity(0.28))) }
    }
  }

  private static let period: TimeInterval = 36
  /// The colors move so little in this time that no step can be seen.
  private static let frame: TimeInterval = 0.2
  private static let anchors = [
    CGPoint(x: 0.12, y: 0.12), CGPoint(x: 0.9, y: 0.32), CGPoint(x: 0.45, y: 0.88),
  ]
}
