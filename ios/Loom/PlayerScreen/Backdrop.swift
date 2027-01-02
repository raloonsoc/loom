import LoomCore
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
      return passed.truncatingRemainder(dividingBy: Drift.period) / Drift.period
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
      guard let cover else {
        colors = nil
        return
      }
      colors = await covers.colors(cover)
    }
  }

  private func glow(_ colors: CoverColors, _ turn: Double) -> some View {
    let ground = scheme == .dark ? Ground.dark : .light
    return Canvas { context, size in
      let whole = Path(CGRect(origin: .zero, size: size))
      context.fill(whole, with: .color(colors.all[0].color.opacity(Drift.wash(on: ground))))
      let radius = max(size.width, size.height) * Drift.radius
      for i in Drift.colors {
        let place = Drift.center(of: i, at: turn)
        let center = CGPoint(x: place.x * size.width, y: place.y * size.height)
        let color = colors.all[i].color
        let strength = Drift.strength(of: i, on: ground)
        let gradient = Gradient(
          stops: Drift.fade.map { part, rest in
            .init(color: color.opacity(strength * rest), location: part)
          })
        context.fill(
          whole,
          with: .radialGradient(gradient, center: center, startRadius: 0, endRadius: radius))
      }
      context.fill(whole, with: .color(Color.page.opacity(Drift.veil(on: ground))))
    }
  }

  /// The colors move so little in this time that no step can be seen.
  private static let frame: TimeInterval = 1 / 15
}
