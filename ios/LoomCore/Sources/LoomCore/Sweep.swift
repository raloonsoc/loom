import Foundation

/// How far the voice is in a line at each moment. It goes through the start of every word on time, but its speed
/// changes little by little.
public struct Sweep: Sendable {
  private struct Point {
    var time: Double
    var place: Double
    var slope = 0.0
  }

  private static let lastWord = 500
  private static let pause = 80
  private static let thinnest = 0.01

  /// Where each character starts, and where the last one ends.
  private var edges = [0.0]
  private var points: [Point] = []

  /// `widths` is how much each character takes on screen.
  public init(_ line: LyricLine, widths: [Double]) {
    let count = line.text.count
    for i in 0..<count {
      edges.append(edges[i] + max(i < widths.count ? widths[i] : 0, Self.thinnest))
    }
    for (i, word) in line.words.enumerated() {
      add(word.start, word.from)
      let next = i + 1 < line.words.count ? line.words[i + 1] : nil
      let end = word.end ?? next?.start ?? (word.start + Self.lastWord)
      if let next {
        // The voice rests between words only if there is a pause to notice.
        if next.start - end > Self.pause, end > word.start { add(end, word.to) }
      } else {
        add(max(end, word.start + 1), count)
      }
    }
    smooth()
  }

  private mutating func add(_ time: Int, _ character: Int) {
    let time = Double(time)
    // Two words at the same moment: the later one counts.
    if let last = points.last, time <= last.time { points.removeLast() }
    points.append(Point(time: time, place: edges[min(max(character, 0), edges.count - 1)]))
  }

  /// A curve that never goes back (Fritsch and Carlson).
  private mutating func smooth() {
    let speeds = zip(points, points.dropFirst()).map {
      ($1.place - $0.place) / ($1.time - $0.time)
    }
    guard let first = speeds.first, let last = speeds.last else { return }
    points[0].slope = first
    points[points.count - 1].slope = last
    for i in speeds.indices.dropFirst() where speeds[i - 1] > 0 && speeds[i] > 0 {
      let before = points[i].time - points[i - 1].time
      let after = points[i + 1].time - points[i].time
      let near = 2 * after + before
      let far = after + 2 * before
      points[i].slope = (near + far) / (near / speeds[i - 1] + far / speeds[i])
    }
  }

  /// How many characters have been sung, with a fraction inside the current one.
  public func at(_ position: Double) -> Double {
    guard let first = points.first, let last = points.last, position > first.time else { return 0 }
    let count = edges.count - 1
    guard position < last.time, let next = points.firstIndex(where: { $0.time > position }) else {
      return Double(count)
    }
    let (a, b) = (points[next - 1], points[next])
    let length = b.time - a.time
    let t = (position - a.time) / length
    let rest = 1 - t
    let place =
      a.place * (1 + 2 * t) * rest * rest + a.slope * length * t * rest * rest
      + b.place * t * t * (3 - 2 * t) - b.slope * length * t * t * rest
    guard let character = edges.lastIndex(where: { $0 <= place }) else { return 0 }
    if character >= count { return Double(count) }
    let part = (place - edges[character]) / (edges[character + 1] - edges[character])
    return Double(character) + min(max(part, 0), 1)
  }
}

/// A player that only says now and then where it is stays still in between. This keeps going at an even pace
/// meanwhile, for things that move on every frame. Times are in milliseconds.
public struct SmoothClock: Sendable {
  private var frame = 0.0
  private var now: Double?
  private var said = -1
  private var saidAt = 0.0

  private static let longest = 1200.0
  private static let jump = 150.0
  private static let settle = 400.0

  public init() {}

  public mutating func at(frame: Double, player: Int) -> Double {
    let passed = frame - self.frame
    self.frame = frame
    if player != said {
      said = player
      saidAt = frame
    }
    // Without news for a while the song has stopped, whatever the reason.
    let real = Double(player) + min(frame - saidAt, Self.longest)
    var next = real
    if let now, (0...500).contains(passed), abs(real - now - passed) <= Self.jump {
      let expected = now + passed
      next = expected + (real - expected) * (1 - exp(-passed / Self.settle))
    }
    now = next
    return next
  }
}
