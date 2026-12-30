import Testing

@testable import LoomCore

struct ForYouTests {
  private static let day = 86_400_000
  private static let now = 400 * day

  private static func song(_ id: String, _ artist: String) -> Song {
    let first = artist.prefix { $0 != "," }
    return Song(
      id: id, title: "Song \(id)", artist: String(first), duration: 200, displayArtist: artist)
  }

  /// Two groups of artists that sing together, and one apart.
  private static let songs: [Song] =
    (1...40).map { song("a\($0)", $0 % 4 == 0 ? "Ana, Bea" : $0 % 2 == 0 ? "Bea" : "Ana") }
    + (1...40).map { song("c\($0)", $0 % 4 == 0 ? "Cid, Dan" : $0 % 2 == 0 ? "Dan" : "Cid") }
    + (1...40).map { song("e\($0)", "Eva") }

  private func heard(
    _ id: String, _ daysAgo: Int, seconds: Int = 200, came: Came = .next, left: Left = .finished,
    again: Int = 0
  ) -> Heard {
    Heard(
      song: id, title: "", artist: Self.songs.first { $0.id == id }?.artist,
      startedAt: Self.now - daysAgo * Self.day, listened: seconds * 1000, length: 200_000,
      came: came, left: left, again: again)
  }

  private func taste(
    _ history: [Heard] = [], starred: Set<String> = [], hidden: Set<String> = []
  ) -> Taste {
    Taste(history: history, songs: Self.songs, starred: starred, hidden: hidden, now: Self.now)
  }

  @Test func whatSomeoneDoesSaysHowMuchTheyLikeIt() {
    let taste = taste()
    let order = [
      heard("a1", 1, seconds: 3, left: .skipped), heard("a1", 1, seconds: 60, left: .skipped),
      heard("a1", 1, seconds: 60, left: .changed), heard("a1", 1, seconds: 120, left: .skipped),
      heard("a1", 1), heard("a1", 1, came: .chosen), heard("a1", 1, came: .back),
      heard("a1", 1, came: .back, again: 2),
    ].map(taste.value)
    #expect(order == order.sorted())
    #expect(order[0] < -0.9 && order[2] == 0)
    // Taking off a song that was chosen by mistake does not count in its favour.
    #expect(taste.value(heard("a1", 1, seconds: 3, came: .chosen, left: .skipped)) < -0.9)
  }

  @Test func mixesKeepTogetherWhoGoesTogether() throws {
    let mixes = taste([heard("a1", 2), heard("c1", 1)])
      .mixes(seed: 7, pictures: ["ana": "pic-ana"], size: 30)
    #expect(mixes.count >= 2)
    let all = mixes.flatMap(\.songs).map(\.id)
    #expect(Set(all).count == all.count)
    let ana = try #require(mixes.first { $0.note.hasPrefix("Ana") || $0.note.hasPrefix("Bea") })
    #expect(ana.note.contains("Ana") && ana.note.contains("Bea"))
    #expect(ana.cover == "pic-ana")
    #expect(mixes.map(\.name).prefix(2) == ["Mix 1", "Mix 2"])
  }

  @Test func mixesChangeWithTheDayAndNotWithinIt() {
    let taste = taste()
    func ids(_ seed: Int) -> [[String]] {
      taste.mixes(seed: seed, pictures: [:], size: 20).map { $0.songs.map(\.id) }
    }
    #expect(ids(1) == ids(1))
    #expect(ids(1) != ids(2))
    let nothing = Taste(history: [], songs: [], starred: [], hidden: [], now: Self.now)
    #expect(nothing.mixes(seed: 1, pictures: [:]).isEmpty)
  }

  /// Dictionaries have another order every time the app opens, and that must not reach the mixes.
  @Test func mixesAreTheSameAfterClosingTheApp() {
    let friends = ["Bea", "Cid", "Dan", "Eva", "Fay", "Gus", "Hal", "Ian", "Joe"]
    let songs = friends.flatMap { friend in
      (1...4).map { Self.song("\(friend)\($0)", "\(friend), Ana") }
    }
    let taste = Taste(history: [], songs: songs, starred: [], hidden: [], now: Self.now)
    let mix = taste.mixes(seed: 7, pictures: [:], size: 20).first
    #expect(mix?.songs.map(\.id).prefix(6) == ["Cid4", "Dan2", "Fay2", "Bea3", "Joe4", "Ian4"])
  }

  @Test func likedSongsComeUpMoreAndTheRejectedOnesDoNot() {
    let liked = (1...5).flatMap { n in (3...8).map { heard("e\(n)", $0, came: .chosen) } }
    let rejected = (6...10).flatMap { n in
      (3...5).map { heard("e\(n)", $0, seconds: 4, left: .skipped) }
    }
    let taste = taste(liked + rejected, hidden: ["e11"])
    let times = (1...40).flatMap { seed in
      taste.mixes(seed: seed, pictures: [:], size: 20).flatMap(\.songs)
    }.counted(by: \.id)
    func average(_ range: ClosedRange<Int>) -> Double {
      Double(range.reduce(0) { $0 + (times["e\($1)"] ?? 0) }) / Double(range.count)
    }
    #expect(average(1...5) > average(20...40) * 1.5)
    #expect((6...11).allSatisfy { times["e\($0)"] == nil })
  }

  @Test func onRepeatNeedsMoreThanOneListen() {
    let taste = taste([
      heard("a1", 1), heard("a1", 2), heard("a2", 1), heard("c1", 3, again: 1), heard("e1", 40),
      heard("e1", 41),
    ])
    #expect(taste.onRepeat().map(\.id) == ["a1", "c1"])
    #expect(self.taste([heard("a1", 1), heard("a1", 2)], hidden: ["a1"]).onRepeat().isEmpty)
  }

  @Test func forgottenWereLikedLongAgo() {
    let old =
      [100, 101, 102].map { heard("a1", $0) } + [100, 101, 102, 3].map { heard("a2", $0) } + [
        heard("a3", 100)
      ]
    let found = taste(old, starred: ["c1", "c2"]).forgotten(seed: 1) {
      Self.now - ($0.id == "c1" ? 90 : 1) * Self.day
    }
    #expect(Set(found.map(\.id)) == ["a1", "c1"])
  }

  @Test func hidingSeveralSongsOfAnArtistCountsAgainstThem() {
    let many = taste(hidden: ["e1", "e2", "e3", "e4"]).likesArtist("EVA")
    #expect(many < taste(hidden: ["e1", "e2"]).likesArtist("Eva") / 2)
  }
}
