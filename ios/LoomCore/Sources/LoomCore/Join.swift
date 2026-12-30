import Foundation

/// A piece of music that goes from one song into the next. It replaces the first song from `leave` on and the
/// second one until `enter`; the second song takes over `drop` seconds into it. All times are in seconds.
///
/// The piece starts exactly as loud as the first song and ends as loud as the second. In between, after `glide`
/// seconds, both play at one same loudness, `gainA` and `gainB` times their own.
///
/// Compressed audio needs what came just before to sound right: `lead` is how much of it the second song needs.
public struct Join: Hashable, Codable, Sendable {
  public var leave: Double
  public var enter: Double
  public var drop: Double
  public var length: Double
  public var glide: Double
  public var lead: Double
  public var gainA: Double
  public var gainB: Double

  /// Which volumes to play everything at so that no step is heard, when the songs alone play at `a` and `b`.
  public func levels(_ a: Double, _ b: Double) -> Levels { Levels(join: self, a: a, b: b) }

  public struct Levels: Sendable {
    /// Seconds a song takes to change its volume without anyone noticing.
    private static let ease = 10.0

    private let join: Join
    private let a: Double
    private let b: Double
    // The player cannot go above 1. A song that would need it gets quieter little by little instead.
    private let from: Double
    private let to: Double

    fileprivate init(join: Join, a: Double, b: Double) {
      self.join = join
      self.a = a
      self.b = b
      from = min(1, a / join.gainA)
      to = min(1, b / join.gainB)
    }

    private var aEnd: Double { from * join.gainA }
    private var bStart: Double { to * join.gainB }

    /// When the first song starts to change, in seconds before `leave`.
    public var ahead: Double { a - aEnd > 0.001 ? Self.ease : 0 }
    public var after: Double { b - bStart > 0.001 ? Self.ease : 0 }

    public func first(at time: Double) -> Double {
      between(a, aEnd, 1 - (join.leave - time) / Self.ease)
    }

    public func second(at time: Double) -> Double {
      between(bStart, b, (time - join.enter) / Self.ease)
    }

    public func inside(at time: Double) -> Double {
      let (glide, length) = (join.glide, join.length)
      if time < glide { return between(aEnd, from, time / glide) }
      if time > length - glide { return between(bStart, to, (length - time) / glide) }
      return between(from, to, (time - glide) / (length - 2 * glide))
    }

    private func between(_ x: Double, _ y: Double, _ part: Double) -> Double {
      exp(log(x) + (log(y) - log(x)) * min(max(part, 0), 1))
    }
  }
}
