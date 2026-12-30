import Foundation

/// One time that a song plays, to know whether it counts as heard. Only the time it sounds adds up.
public struct Listen: Sendable {
  public let song: Song
  /// In milliseconds since 1970.
  public let startedAt: Int
  private var since: ContinuousClock.Instant?
  private var total = Duration.zero

  private static let shortest = Duration.seconds(5)
  private static let enough = Duration.seconds(240)

  public init(_ song: Song, startedAt: Int) {
    self.song = song
    self.startedAt = startedAt
  }

  public mutating func running(_ on: Bool, at now: ContinuousClock.Instant = .now) {
    total = heard(at: now)
    since = on ? now : nil
  }

  /// Half of the song, or four minutes of a long one.
  public func isComplete(at now: ContinuousClock.Instant = .now) -> Bool {
    let half = Duration.seconds(song.duration) / 2
    return heard(at: now) >= max(min(half, Self.enough), Self.shortest)
  }

  private func heard(at now: ContinuousClock.Instant) -> Duration {
    total + (since.map { now - $0 } ?? .zero)
  }
}

extension Song {
  /// Songs louder than the rest are turned down. None is turned up, since it could distort.
  public var volume: Float {
    guard let gain = replayGain?.trackGain else { return 1 }
    return Float(min(max(pow(10, gain / 20), 0.05), 1))
  }
}
