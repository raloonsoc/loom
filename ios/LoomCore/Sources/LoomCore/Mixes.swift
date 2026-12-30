import Foundation

extension Taste {
  private static let disliked = -1.2
  private static let leaderCount = 12
  private static let fewestArtists = 3
  private static let mostArtists = 8
  private static let fewestSongs = 10
  private static let together = 30 * 60_000

  /// A few lists of what is liked, each around artists that go together. The same `seed` gives the same ones.
  public func mixes(
    seed: Int, pictures: [String: String], count: Int = 4, size: Int = 50
  ) -> [Mix] {
    var maker = Maker(taste: self, random: SeededGenerator(seed: seed), size: size)
    for _ in 0..<count { maker.add(pictures: pictures) }
    return maker.found
  }

  /// All that is suggested for a day, in the order it is shown. Those without enough to go on have no songs.
  public func lists(seed: Int, pictures: [String: String]) -> [Mix] {
    mixes(seed: seed, pictures: pictures) + [
      Mix(id: Mix.onRepeat, name: "On repeat", note: "What you play most", songs: onRepeat()),
      Mix(
        id: Mix.forgotten, name: "Forgotten", note: "Not played in a while",
        songs: forgotten(seed: seed) { song in
          date(song.starred).map { Int($0.timeIntervalSince1970 * 1000) }
        }),
    ]
  }

  private func offered(_ song: Song) -> Bool {
    !hidden.contains(song.id) && likes(song) > Self.disliked
  }

  /// How likely a song is to be picked: liked ones more, just heard ones less, and always some chance for the rest.
  private func weight(_ song: Song) -> Double {
    let liked = min(max(likes(song), -1.5), 6)
    let artist = artists(of: song).map { artists[$0] ?? 0 }.max() ?? 0
    let rest = lastHeard[song.id].map { 1 - 0.7 * pow(0.5, Double(now - $0) / Self.day / 1.5) }
    return max(0.6 + liked * 0.5, 0.05) * (1 + min(max(artist, 0), 30) / 10) * (rest ?? 1)
  }

  /// Which artists go together: they share songs, or are listened to one after the other.
  private func ties() -> [String: [String: Double]] {
    var ties: [String: [String: Double]] = [:]
    func tie(_ a: String, _ b: String, by weight: Double) {
      if a == b { return }
      ties[a, default: [:]][b, default: 0] += weight
      ties[b, default: [:]][a, default: 0] += weight
    }
    for song in songs {
      let people = artists(of: song)
      for (i, one) in people.enumerated() {
        for other in people.dropFirst(i + 1) { tie(one, other, by: 1) }
      }
    }
    let liked = history.filter { value($0) > 0 && known[$0.song] != nil }
    for (a, b) in zip(liked, liked.dropFirst()) where b.startedAt - a.startedAt <= Self.together {
      guard let from = known[a.song].flatMap({ artists(of: $0).first }),
        let to = known[b.song].flatMap({ artists(of: $0).first })
      else { continue }
      tie(from, to, by: 0.4 * fade(b.startedAt, halfDays: 45))
    }
    return ties
  }

  private struct Maker {
    let taste: Taste
    var random: SeededGenerator
    let size: Int
    let ties: [String: [String: Double]]
    /// The songs of each artist.
    let songs: [String: [Song]]
    /// The artists, the most liked first.
    let ranked: [String]
    var used: Set<String> = []
    var led: Set<String> = []
    var found: [Mix] = []

    init(taste: Taste, random: SeededGenerator, size: Int) {
      self.taste = taste
      self.random = random
      self.size = size
      ties = taste.ties()
      let songs: [String: [Song]] = taste.songs.filter(taste.offered).reduce(into: [:]) {
        for who in taste.artists(of: $1) { $0[who, default: []].append($1) }
      }
      self.songs = songs
      ranked = songs.keys.sorted { a, b in
        let (likesA, likesB) = (taste.artists[a] ?? 0, taste.artists[b] ?? 0)
        return likesA == likesB ? a < b : likesA > likesB
      }
    }

    mutating func add(pictures: [String: String]) {
      guard let (group, close) = nextGroup() else { return }
      let songs = pick(from: group)
      if songs.count < Taste.fewestSongs { return }
      used.formUnion(songs.map(\.id))
      led.formUnion(group.prefix(min(close, 3)))
      let present = songs.flatMap(taste.artists(of:)).counted(by: \.self)
      let people =
        group.prefix(1) + group.dropFirst().sorted { present[$0] ?? 0 > present[$1] ?? 0 }
      let order = Shuffle.balanced(songs, heard: [:], now: taste.now, using: &random)
        .map { songs[$0] }
      found.append(
        Mix(
          id: "mix\(found.count + 1)", name: "Mix \(found.count + 1)",
          note: people.filter { present[$0] != nil }.prefix(3).map { taste.names[$0] ?? $0 }
            .joined(separator: ", "),
          cover: people.lazy.compactMap { pictures[$0] }.first
            ?? order.lazy.compactMap(\.coverArt).first,
          songs: order))
    }

    private func room(_ group: [String]) -> Int {
      group.flatMap { songs[$0] ?? [] }.unique(by: \.id).count { !used.contains($0.id) }
    }

    /// Someone liked and who goes with them, and how many of those are really close.
    private mutating func nextGroup() -> (group: [String], close: Int)? {
      let leaders = ranked.lazy.filter { [self] who in !led.contains(who) && room([who]) >= 3 }
        .prefix(Taste.leaderCount)
      let drawn = drawn(Array(leaders), using: &random) { [taste] who in
        pow(max(taste.artists[who] ?? 0, 0.1), 2)
      }
      guard let leader = drawn.first else { return nil }
      var group = [leader]
      var close = 1
      while group.count < Taste.mostArtists,
        group.count < Taste.fewestArtists || Double(room(group)) < Double(size) * 1.6
      {
        if let next = closest(to: group) {
          close += 1
          group.append(next)
        } else if room(group) < size,
          // Without anyone close, whoever is liked most, but only if songs are missing.
          let next = ranked.first(where: { !group.contains($0) && !led.contains($0) })
        {
          group.append(next)
        } else {
          break
        }
      }
      return (group, close)
    }

    private mutating func closest(to group: [String]) -> String? {
      var near: [String: Double] = [:]
      for (i, one) in group.enumerated() {
        for (other, weight) in ties[one] ?? [:] {
          near[other, default: 0] += weight / Double(i + 1)
        }
      }
      // Sorted, because a dictionary has another order every time the app opens.
      let names = near.keys.sorted().filter {
        !group.contains($0) && !led.contains($0) && songs[$0] != nil
      }
      return drawn(names, using: &random) { [taste] who in
        (near[who] ?? 0) * (1 + max(taste.artists[who] ?? 0, 0))
      }.first
    }

    private mutating func pick(from group: [String]) -> [Song] {
      let limit = max(size / group.count * 2, 8)
      var taken: [String: Int] = [:]
      let all = group.flatMap { songs[$0] ?? [] }.unique(by: \.id).filter { !used.contains($0.id) }
      let picked = drawn(all, using: &random, weight: taste.weight).filter { song in
        guard let main = taste.artists(of: song).first(where: group.contains) else { return false }
        taken[main, default: 0] += 1
        return taken[main, default: 0] <= limit
      }
      return Array(picked.prefix(size))
    }
  }
}
