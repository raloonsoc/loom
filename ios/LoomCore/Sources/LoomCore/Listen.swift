import Foundation

/// One time that a song plays, to know whether it counts as heard. Only the time it sounds adds up.
public struct Listen: Sendable {
  public let song: Song
  /// In milliseconds since 1970.
  public let startedAt: Int
  public let came: Came
  /// Times it was started again from the beginning without leaving it.
  public private(set) var again = 0
  private var restartedAt: ContinuousClock.Instant?
  private var since: ContinuousClock.Instant?
  private var total = Duration.zero

  private static let shortest = Duration.seconds(5)
  private static let enough = Duration.seconds(240)
  private static let shortestSkipped = Duration.seconds(1)
  private static let regret = Duration.seconds(5)

  public init(_ song: Song, startedAt: Int, came: Came = .next) {
    self.song = song
    self.startedAt = startedAt
    self.came = came
  }

  public mutating func restarted(at now: ContinuousClock.Instant = .now) {
    again += 1
    restartedAt = now
  }

  /// It was only on the way to the song before.
  public mutating func notRestarted(at now: ContinuousClock.Instant = .now) {
    guard let restartedAt, now - restartedAt < Self.regret else { return }
    again -= 1
    self.restartedAt = nil
  }

  /// Nil if it says nothing: a song taken off at once does, unless it was only passed over on the way
  /// to another.
  public func record(_ left: Left, at now: ContinuousClock.Instant = .now) -> PlayRecord? {
    let heard = heard(at: now)
    if heard < (left == .skipped ? Self.shortestSkipped : Self.shortest) { return nil }
    return PlayRecord(
      song: song.id, title: song.title, artist: song.artist, artistId: song.artistId,
      album: song.album, albumId: song.albumId, cover: song.coverArt, started: startedAt,
      listened: Int(heard / .milliseconds(1)), done: isComplete(at: now),
      length: song.duration * 1000, came: came.rawValue, ended: left.rawValue, again: again)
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
