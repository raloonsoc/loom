/// Words people write between names, or leave out. They only count if they are found.
private let joiners: Set = [
  "y", "e", "and", "x", "con", "with", "ft", "feat", "featuring", "de", "del", "by", "por", "the",
]

/// Letters are compared by number, which is much faster than comparing text.
private typealias Word = [UInt16]

/// `weight` is out of 10.
private struct Field: Sendable {
  let words: [Word]
  let joined: Word
  let weight: Int

  init(_ text: String?, weight: Int) {
    words = text.map { LoomCore.words($0).map { Word($0.utf16) } } ?? []
    joined = Word(words.joined())
    self.weight = weight
  }
}

private struct Asked {
  let word: Word
  let isJoiner: Bool
  let isLast: Bool
}

/// Finds things by any words of their name, artist and album, in any order. The best come first.
public struct SearchIndex<Item: Sendable>: Sendable {
  private let entries: [(item: Item, fields: [Field])]

  public struct Hit: Sendable {
    public let item: Item
    public let score: Int
  }

  public init(_ items: [Item], fields: (Item) -> [String?]) {
    let weights = [10, 9, 4, 9]
    entries = items.map { item in
      (item, zip(fields(item), weights).map { Field($0, weight: $1) })
    }
  }

  public func find(_ query: String, limit: Int = .max) -> [Hit] {
    let asked = words(query)
    if asked.isEmpty { return [] }
    let all = asked.enumerated().map { i, word in
      Asked(
        word: Word(word.utf16), isJoiner: joiners.contains(word) && asked.count > 1,
        isLast: i == asked.count - 1)
    }
    // Spelling mistakes are only forgiven when there is nothing written just like that.
    let exact = find(all, typos: false, limit: limit)
    return exact.isEmpty ? find(all, typos: true, limit: limit) : exact
  }

  private func find(_ asked: [Asked], typos: Bool, limit: Int) -> [Hit] {
    let whole = Word(asked.map(\.word).joined())
    let hits = entries.compactMap { entry -> Hit? in
      let score = score(entry.fields, asked, whole, typos: typos)
      return score > 0 ? Hit(item: entry.item, score: score) : nil
    }
    return Array(hits.sorted { $0.score > $1.score }.prefix(limit))
  }

  private func score(_ fields: [Field], _ asked: [Asked], _ whole: Word, typos: Bool) -> Int {
    var total = 0
    var counted = 0
    for word in asked {
      var best = 0
      for field in fields { best = max(best, quality(word, field, typos: typos) * field.weight) }
      if best > 0 {
        counted += 1
      } else if !word.isJoiner {
        // "blackpink" is also "black pink", and "mi gente" also "migente".
        return together(fields, whole)
      }
      total += best
    }
    if counted == 0 { return together(fields, whole) }
    let score = total / counted
    let name = fields[0]
    if name.words.isEmpty { return score }
    if name.joined == whole { return score + 1000 }
    if name.words.allSatisfy({ there in asked.contains { $0.word == there } }) {
      return score + 500
    }
    return name.joined.starts(with: whole) ? score + 200 : score
  }

  private func together(_ fields: [Field], _ whole: Word) -> Int {
    if whole.count < 4 { return 0 }
    return fields.reduce(0) { best, field in
      let score = field.joined == whole ? 90 : field.joined.holds(whole) ? 20 : 0
      return max(best, score * field.weight)
    }
  }

  private func quality(_ asked: Asked, _ field: Field, typos: Bool) -> Int {
    let word = asked.word
    var best = field.joined == word ? 100 : 0
    for there in field.words where best < 100 {
      if there == word {
        best = 100
      } else if there.starts(with: word) {
        // The last word is probably still being written.
        best = max(best, asked.isLast ? 70 : 50)
      } else if word.count >= 3, there.holds(word) {
        best = max(best, 15)
      } else if typos, best < 10, isAlike(word, there) {
        best = 10
      }
    }
    return best
  }
}

extension [UInt16] {
  /// Whether `other` is anywhere inside.
  fileprivate func holds(_ other: [UInt16]) -> Bool {
    guard let first = other.first, count >= other.count else { return false }
    return (0...(count - other.count)).contains { at in
      self[at] == first && self[at..<(at + other.count)].elementsEqual(other)
    }
  }
}

func isAlike(_ asked: String, _ there: String) -> Bool {
  isAlike(Word(asked.utf16), Word(there.utf16))
}

/// Whether `asked` is `there`, or how it starts, with a slip: one from four letters, two from eight.
private func isAlike(_ asked: Word, _ there: Word) -> Bool {
  if asked.count < 4 { return false }
  let slips = asked.count >= 8 ? 2 : 1
  if there.count < asked.count - slips { return false }
  // What comes later in a longer word does not matter.
  let width = min(there.count, asked.count + slips)
  var before: [Int] = []
  var previous = Array(0...width)
  for i in 1...asked.count {
    var row = [Int](repeating: i, count: width + 1)
    var least = i
    for j in 1...width {
      let step = asked[i - 1] == there[j - 1] ? 0 : 1
      var slip = min(row[j - 1] + 1, previous[j] + 1, previous[j - 1] + step)
      if i > 1, j > 1, asked[i - 1] == there[j - 2], asked[i - 2] == there[j - 1] {
        slip = min(slip, before[j - 2] + 1)
      }
      row[j] = slip
      least = min(least, slip)
    }
    if least > slips { return false }
    before = previous
    previous = row
  }
  return previous.contains { $0 <= slips }
}

private let release = Pattern(#"\s+-\s+(single|ep)$"#)

func albumIndex(_ albums: [Album]) -> SearchIndex<Album> {
  SearchIndex(albums) { [release.replaced(in: $0.name), $0.artist] }
}

func artistIndex(_ artists: [Artist]) -> SearchIndex<Artist> { SearchIndex(artists) { [$0.name] } }

public func songIndex(_ songs: [Song]) -> SearchIndex<Song> { songIndex(songs) { $0 } }

/// Finds things by the song each one has.
public func songIndex<Item>(_ items: [Item], song: (Item) -> Song) -> SearchIndex<Item> {
  SearchIndex(items) {
    let song = song($0)
    return [song.title, song.artist, song.album, song.displayArtist]
  }
}
