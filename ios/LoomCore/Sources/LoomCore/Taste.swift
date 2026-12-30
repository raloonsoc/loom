import Foundation

public struct Mix: Hashable, Codable, Identifiable, Sendable {
  public var id: String
  public var name: String
  public var note = ""
  /// The picture of its main artist, or of one of its songs.
  public var cover: String?
  public var songs: [Song] = []

  public static let onRepeat = "repeat"
  public static let forgotten = "forgotten"
}

private let between = Pattern(#"[,;/•]|\s[&+]\s|\s(?:feat|ft)\.?\s"#)
private let notes = Pattern(#"\s*[(\[](?:feat|ft|con|with)\b[^)\]]*[)\]]"#)

func key(_ name: String) -> String { words(name).joined(separator: " ") }

extension Song {
  /// Everyone in the song, one by one.
  public var everyone: [String] {
    between.split(subtitle).map(\.trimmed).filter { !$0.isEmpty }
  }

  /// The same song under another id, such as one from outside the library.
  public var sameKey: String {
    key(notes.replaced(in: title)) + "|" + key(everyone.first ?? "")
  }
}

/// What someone likes, worked out from what they listen to. Everything happens on the phone.
public struct Taste: Sendable {
  let songs: [Song]
  let known: [String: Song]
  let history: [Heard]
  let hidden: Set<String>
  let now: Int
  let starredSongs: [Song]
  private(set) var lastHeard: [String: Int] = [:]
  private(set) var liking: [String: Double] = [:]
  /// How much each artist is liked, by the key of their name.
  private(set) var artists: [String: Double] = [:]
  /// How each artist writes their name, by its key.
  private(set) var names: [String: String] = [:]
  /// The keys of who is in each song, by its id.
  private var people: [String: [String]] = [:]

  static let day = 86_400_000.0
  private static let noticed = 5000
  private static let halfLife = 45.0

  /// `now` is in milliseconds since 1970.
  public init(
    history: [Heard], songs: [Song], starred: Set<String>, hidden: Set<String>, now: Int
  ) {
    self.songs = songs
    self.hidden = hidden
    self.now = now
    self.history = history.sorted { $0.startedAt < $1.startedAt }
    known = Dictionary(songs.map { ($0.id, $0) }) { $1 }
    starredSongs = songs.filter { starred.contains($0.id) || $0.starred != nil }
    for song in songs { people[song.id] = named(song.everyone) }
    learnFromHistory()
    learnFromLibrary()
  }

  private mutating func learnFromHistory() {
    for heard in history {
      if heard.listened >= Self.noticed { lastHeard[heard.song] = heard.startedAt }
      let value = value(heard) * fade(heard.startedAt, halfDays: Self.halfLife)
      liking[heard.song, default: 0] += value
      // Songs from outside the library also say which artists are liked.
      let singers =
        people[heard.song] ?? named(Song(id: heard.song, artist: heard.artist).everyone)
      let share = value / Double(max(singers.count, 1)).squareRoot()
      for who in singers { artists[who, default: 0] += share }
    }
  }

  private mutating func learnFromLibrary() {
    for song in starredSongs {
      liking[song.id, default: 0] += 2
      for who in artists(of: song) { artists[who, default: 0] += 1 }
    }
    // Someone who keeps many songs of an artist likes them, even before anything is heard here.
    for (who, count) in songs.flatMap(artists(of:)).counted(by: \.self) {
      artists[who, default: 0] += log(1 + Double(count)) * 0.6
    }
    let unwanted = songs.filter { hidden.contains($0.id) }.flatMap(artists(of:))
    for (who, count) in unwanted.counted(by: \.self) where count >= 3 {
      artists[who]? *= pow(0.5, Double(count - 2))
    }
  }

  private mutating func named(_ everyone: [String]) -> [String] {
    everyone.map { name in
      let key = key(name)
      if names[key] == nil { names[key] = name }
      return key
    }.unique(by: \.self)
  }

  func artists(of song: Song) -> [String] { people[song.id] ?? [] }

  func fade(_ at: Int, halfDays: Double) -> Double {
    pow(0.5, Double(max(now - at, 0)) / Self.day / halfDays)
  }

  private func part(_ heard: Heard) -> Double {
    let length = heard.length > 0 ? heard.length : (known[heard.song]?.duration ?? 0) * 1000
    return length <= 0 ? 0.5 : min(max(Double(heard.listened) / Double(length), 0), 1)
  }

  /// From about -1, taken off at once, to more than 2, asked for and heard again.
  func value(_ heard: Heard) -> Double {
    let part = part(heard)
    let base =
      if part >= 0.85 || heard.left == .finished {
        1.0
      } else if part >= 0.5 {
        0.5
      } else {
        switch heard.left {
        case .skipped: part - 1
        case .unknown: -0.2
        default: 0.0
        }
      }
    let wanted =
      switch heard.came {
      case .next: 0.0
      case .chosen: 0.6
      case .back: 1.0
      }
    return base + (base > 0 ? wanted : 0) + Double(min(heard.again, 3)) * 0.8
  }

  public func likes(_ song: Song) -> Double { liking[song.id] ?? 0 }
  public func likesArtist(_ name: String) -> Double { artists[key(name)] ?? 0 }

  /// What is playing the most lately.
  public func onRepeat(size: Int = 30) -> [Song] {
    var score: [String: Double] = [:]
    var times: [String: Int] = [:]
    for heard in history where Double(now - heard.startedAt) < 30 * Self.day {
      let value = value(heard)
      score[heard.song, default: 0] += value * fade(heard.startedAt, halfDays: 8)
      if value > 0 { times[heard.song, default: 0] += 1 + heard.again }
    }
    let ranked = score.filter { $0.value > 0 && times[$0.key] ?? 0 >= 2 }
      .sorted { $0.value == $1.value ? $0.key < $1.key : $0.value > $1.value }
    return Array(
      ranked.compactMap { known[$0.key] }.filter { !hidden.contains($0.id) }.prefix(size))
  }

  /// Liked once, and not heard for a long time. `starredAt` says when a song was, in milliseconds since 1970.
  public func forgotten(seed: Int, size: Int = 50, starredAt: (Song) -> Int?) -> [Song] {
    let before = now - Int(45 * Self.day)
    var once: [String: Double] = [:]
    for heard in history { once[heard.song, default: 0] += value(heard) }
    for song in starredSongs where starredAt(song) ?? now < before {
      once[song.id, default: 0] += 2
    }
    var random = SeededGenerator(seed: seed)
    // Sorted, because a dictionary has another order every time the app opens.
    let songs = once.filter { $0.value >= 2 && lastHeard[$0.key] ?? 0 < before }.keys.sorted()
      .compactMap { known[$0] }.filter { !hidden.contains($0.id) }
    return Array(drawn(songs, using: &random) { once[$0.id] ?? 0 }.prefix(size))
  }

  /// Pictures of artists, to be found by any of the ways their name is written.
  public static func pictures(_ artists: [Artist]) -> [String: String] {
    Dictionary(artists.compactMap { artist in artist.coverArt.map { (key(artist.name), $0) } }) {
      $1
    }
  }
}

/// All of them in a random order, where those that weigh more tend to come before.
func drawn<Item>(
  _ items: [Item], using random: inout SeededGenerator, weight: (Item) -> Double
) -> [Item] {
  items.map { item in
    let luck = max(Double.random(in: 0..<1, using: &random), 1e-9)
    return (item, pow(luck, 1 / max(weight(item), 1e-6)))
  }.sorted { $0.1 > $1.1 }.map(\.0)
}
