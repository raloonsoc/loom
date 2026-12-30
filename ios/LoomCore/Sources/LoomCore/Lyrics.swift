import Foundation

/// When a piece of a line is sung. `from` and `to` are places in its text, counted in characters, `to` excluded.
/// Times are in milliseconds.
public struct LyricWord: Hashable, Codable, Sendable {
  public var from: Int
  public var to: Int
  public var start: Int
  public var end: Int?
}

public struct LyricLine: Hashable, Codable, Sendable {
  public var text: String
  public var start: Int?
  public var words: [LyricWord] = []

  /// When the last word ends, if the words say it.
  var end: Int? { words.last?.end }
}

public struct Lyrics: Hashable, Codable, Sendable {
  public var lines: [LyricLine] = []
  public var isSynced = false

  public var hasWords: Bool { lines.contains { !$0.words.isEmpty } }
  public var isEmpty: Bool { lines.allSatisfy { $0.text.isBlank } }

  /// Index of the line being sung, or -1 before the first one.
  public func line(at position: Int) -> Int {
    var low = 0
    var high = lines.count
    while low < high {
      let middle = (low + high) / 2
      if lines[middle].start ?? 0 <= position { low = middle + 1 } else { high = middle }
    }
    return low - 1
  }

  /// The line to show: the next one comes a little early, but not before the last word of this one ends.
  public func lineShown(at position: Int) -> Int {
    let next = line(at: position + Self.early)
    guard next > 0, let end = lines[next - 1].end else { return next }
    return position < min(end, lines[next].start ?? 0) ? next - 1 : next
  }

  /// How strongly a line is seen while another one is sung, like on the desktop.
  public static func strength(of line: Int, whileSinging shown: Int) -> Double {
    if shown < 0 { return unsung }
    return switch abs(line - shown) {
    case 0: 1
    case 1: 0.2
    case 2: 0.14
    default: 0.1
    }
  }

  /// What has not been sung yet of a line that is being sung.
  public static let unsung = 0.45
  private static let early = 150
  private static let stamp = Pattern(#"\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]"#)

  /// Reads LRC text, or plain text when it has no time marks.
  public static func parse(_ text: String) -> Lyrics {
    let lines = text.trimmed.split(omittingEmptySubsequences: false, whereSeparator: \.isNewline)
      .map(String.init)
    let timed = lines.flatMap { line in
      let words = stamp.replaced(in: line).trimmed
      return stamp.matches(in: line).map { mark in
        let seconds = (Int(mark[1]) ?? 0) * 60 + (Int(mark[2]) ?? 0)
        let fraction = mark[3].padding(toLength: 3, withPad: "0", startingAt: 0)
        return LyricLine(text: words, start: seconds * 1000 + (Int(fraction) ?? 0))
      }
    }
    if timed.isEmpty { return Lyrics(lines: lines.map { LyricLine(text: $0.trimmed) }) }
    return Lyrics(lines: timed.sorted { $0.start ?? 0 < $1.start ?? 0 }, isSynced: true)
  }

  /// Servers count the bytes of a line, with `last` included; here it is characters. Nil when it does not fit.
  static func word(in line: String, first: Int, last: Int, start: Int, end: Int?) -> LyricWord? {
    var bytes = 0
    var from: Int?
    for (i, character) in line.enumerated() {
      if bytes == first { from = i }
      bytes += character.utf8.count
      if let from, bytes == last + 1 {
        return LyricWord(from: from, to: i + 1, start: start, end: end)
      }
    }
    return nil
  }
}
