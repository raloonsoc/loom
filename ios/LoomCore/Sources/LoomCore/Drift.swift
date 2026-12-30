import Foundation

/// Where the colors of a cover are behind Now Playing, in parts of the screen, as they drift like on
/// the desktop.
public enum Drift {
  public static let period: TimeInterval = 30
  private static let reach = 0.24
  private static let anchors = [(0.15, 0.1), (0.85, 0.25), (0.5, 0.85)]
  private static let laps = [(1.0, 2.0), (2.0, 1.0), (1.0, 1.0)]
  public static let colors = 0..<3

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
