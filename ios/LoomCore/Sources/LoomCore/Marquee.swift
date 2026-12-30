import Foundation

/// How a text that does not fit slides, like on the desktop: it waits, goes round once and waits again.
public enum Marquee {
  /// Between the end of the text and its next start.
  public static let gap = 40.0
  private static let perSecond = 28.0
  private static let wait: TimeInterval = 2

  /// How far a text of that width has gone after some seconds.
  public static func offset(after seconds: TimeInterval, width: Double) -> Double {
    let round = (width + gap) / perSecond
    return max(seconds.truncatingRemainder(dividingBy: wait + round) - wait, 0) * perSecond
  }
}
