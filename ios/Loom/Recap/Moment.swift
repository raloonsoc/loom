import SwiftUI

/// The seconds a page has been on screen, and the width it has. Everything that moves is worked out from
/// this, so holding a finger stops it all at once.
struct Moment {
  let now: TimeInterval
  let width: CGFloat

  /// From 0 to 1 in `length` seconds, starting at `from`, slower towards the end.
  func at(_ from: TimeInterval, _ length: TimeInterval = 0.7) -> Double {
    let left = 1 - min(max((now - from) / length, 0), 1)
    return 1 - left * left * left * left
  }

  /// Like `at`, going a little too far and coming back.
  func jump(_ from: TimeInterval, _ length: TimeInterval = 0.6) -> Double {
    let x = min(max((now - from) / length, 0), 1) - 1
    return 1 + 2.4 * x * x * x + 1.4 * x * x
  }

  /// When everything has already come in.
  static let done: TimeInterval = 100
}

/// Counts the seconds while it runs.
struct Clock {
  private var total: TimeInterval = 0
  private var since: Date? = .now

  func seconds(at date: Date) -> TimeInterval {
    total + max(since.map(date.timeIntervalSince) ?? 0, 0)
  }

  mutating func run(_ on: Bool, at date: Date = .now) {
    total = seconds(at: date)
    since = on ? date : nil
  }
}
