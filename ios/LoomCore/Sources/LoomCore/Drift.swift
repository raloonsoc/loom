import Foundation

/// Where the colors of a cover are behind Now Playing, in parts of the screen, as they drift like on
/// the desktop.
public enum Drift {
  public static let period: TimeInterval = 30
  private static let reach = 0.24
  private static let anchors = [(0.15, 0.1), (0.85, 0.25), (0.5, 0.85)]
  private static let laps = [(1.0, 2.0), (2.0, 1.0), (1.0, 1.0)]
  public static let colors = 0..<3

  /// How far a color reaches, in parts of the longest side of the screen.
  public static let radius = 0.52
  /// What is left of a color at each part of the way from its middle to its end.
  public static let fade = [(0.0, 1.0), (0.35, 0.62), (0.7, 0.17), (1.0, 0.0)]

  /// How much of the first color is over the whole screen.
  public static func wash(on ground: Ground) -> Double { ground == .dark ? 0.36 : 0.24 }

  /// How much of a color there is in its middle.
  public static func strength(of color: Int, on ground: Ground) -> Double {
    (ground == .dark ? 0.42 : 0.4) * (color == 1 ? 0.75 : 1)
  }

  /// How much of the page is over the colors. Keeps white text readable over bright covers.
  public static func veil(on ground: Ground) -> Double { ground == .dark ? 0.28 : 0 }

  /// What is left of a color at a distance from its middle, in parts of its radius.
  static func rest(at distance: Double) -> Double {
    for (near, far) in zip(fade, fade.dropFirst()) where distance <= far.0 {
      return near.1 + (far.1 - near.1) * (distance - near.0) / (far.0 - near.0)
    }
    return 0
  }

  /// The middle of a color when `turn`, from 0 to 1, of the period has passed.
  public static func center(of color: Int, at turn: Double) -> (x: Double, y: Double) {
    let (x, y) = anchors[color]
    let (across, down) = laps[color]
    let phase = Double(color) / 3
    return (
      x + reach * sin((turn * across + phase) * 2 * .pi),
      y + reach * cos((turn * down + phase) * 2 * .pi)
    )
  }
}
