import Foundation
import Testing

@testable import LoomCore

extension PlayQueue {
  fileprivate var ids: String { items.map(\.song.id).joined(separator: " ") }
  fileprivate var now: String? { current?.song.id }
  fileprivate func id(_ song: String) -> Int { items.first { $0.song.id == song }?.id ?? -1 }

  fileprivate func with(_ repeats: Repeat) -> PlayQueue {
    var queue = self
    queue.repeats = repeats
    return queue
  }
}

struct PlayQueueTests {
  private static func songs(_ ids: String...) -> [Song] { ids.map { Song(id: $0, title: $0) } }
  private let reverse: Order = { Array($0.indices.reversed()) }
  private let same: Order = { Array($0.indices) }
  private let album = PlayQueue(Self.songs("P1", "P2", "P3"))
  private var mixed: PlayQueue {
    album.addToQueue(Self.songs("A")).addToQueue(Self.songs("B")).playNext(Self.songs("C"))
  }

  @Test func manualSongsPlayBeforeTheList() {
    #expect(mixed.ids == "P1 C A B P2 P3")
  }

  @Test func addingWhileAManualSongPlays() throws {
    let queue = try #require(mixed.next(reverse)?.next(reverse)).addToQueue(Self.songs("D"))
    #expect(queue.now == "A")
    #expect(queue.ids == "P1 C A B D P2 P3")
  }

  @Test func shuffleKeepsManualSongsNextAndComesBack() throws {
    let on = mixed.shuffle(reverse)
    #expect(on.ids == "P1 C A B P3 P2")
    #expect(on.unshuffle().ids == "P1 C A B P2 P3")
    let later = try #require(on.next(reverse)?.next(reverse))
    #expect(later.unshuffle().ids == "P1 A B P2 P3")
    #expect(later.unshuffle().now == "A")
  }

  @Test func shuffleIncludesEarlierSongs() throws {
    let queue = PlayQueue(Self.songs("a", "b", "c", "d"), start: 2).shuffle(reverse)
    #expect(queue.ids == "c d b a")
    let off = try #require(queue.next(reverse)).unshuffle()
    #expect(off.ids == "a b c d")
    #expect(off.now == "d")
  }

  @Test func shuffleWhileAManualSongPlaysRemembersThePlace() throws {
    let added = try #require(album.next(reverse)).addToQueue(Self.songs("A"))
    let queue = try #require(added.next(reverse)).shuffle(reverse)
    #expect(queue.ids == "A P3 P2 P1")
    #expect(queue.unshuffle().ids == "P1 P2 A P3")
    #expect(queue.unshuffle().now == "A")
  }

  @Test func jumpingOverManualSongsKeepsThemNext() {
    let queue = mixed.jump(to: mixed.id("P3"))
    #expect(queue.ids == "P1 P2 P3 C A B")
    #expect(queue.now == "P3")
    let manual = mixed.jump(to: mixed.id("A"))
    #expect(manual.now == "A")
    #expect(manual.pendingManual == 1)
  }

  @Test func previousPutsManualSongsFirstAgain() throws {
    let added = try #require(album.next(reverse)).addToQueue(Self.songs("A"))
    let queue = try #require(added.previous())
    #expect(queue.ids == "P1 A P2 P3")
    #expect(queue.previous() == nil)
  }

  @Test func movingChangesGroup() {
    let up = mixed.move(mixed.id("P3"), to: mixed.id("A"))
    #expect(up.ids == "P1 C P3 A B P2")
    #expect(up.pendingManual == 4)
    let down = mixed.move(mixed.id("C"), to: mixed.id("P3"))
    #expect(down.ids == "P1 A B P2 P3 C")
    #expect(down.pendingManual == 2)
    let on = mixed.shuffle(reverse)
    #expect(on.move(on.id("C"), to: on.id("P2")).unshuffle().ids == "P1 A B P2 P3 C")
  }

  @Test func removing() throws {
    let queue = try #require(mixed.next(reverse))
    #expect(queue.remove(queue.id("P1")).ids == "C A B P2 P3")
    #expect(queue.remove(queue.id("P1")).now == "C")
    #expect(queue.remove(queue.id("C")) == queue)
    #expect(mixed.clearManual().ids == "P1 P2 P3")
  }

  @Test func endOfTheQueue() {
    let end = album.jump(to: album.id("P3"))
    #expect(end.afterEnd(reverse) == nil)
    #expect(end.with(.all).afterEnd(reverse)?.now == "P1")
    #expect(end.with(.one).afterEnd(reverse)?.now == "P3")
    #expect(PlayQueue().next(reverse) == nil)
  }

  @Test func repeatingDropsManualSongsAndAvoidsTheSameSongTwice() throws {
    let all = mixed.with(.all).shuffle(reverse)
    var last = all.jump(to: all.id("P2"))
    while last.cursor < last.items.count - 1 { last = try #require(last.next(reverse)) }
    let again = try #require(last.next(reverse))
    #expect(Set(again.items.map(\.song.id)) == ["P1", "P2", "P3"])
    #expect(again.now != last.now)
  }

  @Test func theNextRoundIsThereOnTheLastSong() {
    let all = PlayQueue(Self.songs("a", "b", "c", "d"), repeats: .all)
    let list = all.jump(to: all.id("d")).goRound(reverse)
    #expect(list.ids == "d a b c")
    #expect(list.previous()?.now == "c")
    #expect(list.previous()?.goRound(reverse).ids == "c d a b")
    let mixed = all.shuffle(reverse)
    #expect(mixed.ids == "a d c b")
    #expect(mixed.goRound(reverse) == mixed)
    let end = mixed.jump(to: mixed.id("b")).goRound(reverse)
    #expect(end.ids == "b d a c")
    #expect(end.loose.count == 3)
    #expect(end.previous()?.now == "c")
    #expect(end.unshuffle().ids == "a b c d")
    #expect(end.unshuffle().now == "b")
    let once = mixed.with(.off)
    #expect(once.jump(to: once.id("b")).goRound(reverse).ids == "a d c b")
  }

  @Test func aRoundAfterASongAddedByHand() throws {
    let one = PlayQueue(Self.songs("a"), repeats: .all)
    #expect(one.goRound(reverse) == one)
    let added = try #require(one.addToQueue(Self.songs("X")).next(reverse))
    #expect(added.goRound(reverse).ids == "X a")
    #expect(added.goRound(reverse).shuffle(reverse).ids == "X a")
    #expect(added.goRound(reverse).next(reverse)?.goRound(reverse).now == "a")
  }

  /// However long it plays, there is always something next and no song is missing from a round.
  @Test func goesRoundForever() throws {
    var random = SeededGenerator(seed: 3)
    var queue = PlayQueue(Self.songs("a", "b", "c", "d", "e"), repeats: .all)
      .shuffle { Shuffle.pure($0, using: &random) }
    var heard: [String] = []
    for _ in 0..<400 {
      #expect(!queue.upcoming.isEmpty)
      heard.append(try #require(queue.now))
      queue = try #require(queue.next { Shuffle.pure($0, using: &random) })
        .goRound { Shuffle.pure($0, using: &random) }
    }
    #expect(zip(heard, heard.dropFirst()).allSatisfy { $0 != $1 })
    #expect((0...(heard.count - 9)).allSatisfy { Set(heard[$0..<($0 + 9)]).count == 5 })
  }

  @Test func survivesSaving() throws {
    let on = mixed.shuffle(reverse)
    let saved = try JSONEncoder().encode(on)
    #expect(try JSONDecoder().decode(PlayQueue.self, from: saved) == on)
  }

  @Test func balancedShuffleSpreadsArtistsAndDelaysRecentSongs() {
    let list = (0..<200).map { Song(id: "\($0)", title: "\($0)", artist: "artist \($0 % 10)") }
    let heard = Dictionary(uniqueKeysWithValues: (0..<50).map { ("\($0)", 1_000_000) })
    for seed in 0..<20 {
      var random = SeededGenerator(seed: seed)
      let order = Shuffle.balanced(list, heard: heard, now: 1_000_000, using: &random)
      #expect(order.sorted() == Array(list.indices))
      let together = zip(order, order.dropFirst()).count { list[$0].artist == list[$1].artist }
      #expect(together <= 2)
      #expect(order.prefix(50).count { $0 < 50 } <= 8)
    }
    var random = SeededGenerator(seed: 0)
    #expect(Shuffle.balanced([], heard: [:], now: 0, using: &random).isEmpty)
  }

  @Test func someSongsOfAHugeLibraryAreTakenFromAllOfIt() {
    let library = (0..<2000).map { Song(id: "\($0)", title: "\($0)") }
    var random = SeededGenerator(seed: 1)
    let some = Shuffle.some(of: library, most: 500, using: &random)
    #expect(some.count == 500 && Set(some.map(\.id)).count == 500)
    // A quarter of them, more or less, comes from each quarter of the library.
    let quarters = Dictionary(grouping: some) { (Int($0.id) ?? 0) / 500 }.mapValues(\.count)
    #expect(quarters.count == 4 && quarters.values.allSatisfy { (90...160).contains($0) })
    #expect(Shuffle.some(of: library, most: 500, using: &random) != some)
    let few = Array(library.prefix(3))
    #expect(Set(Shuffle.some(of: few, most: 500, using: &random)) == Set(few))
    #expect(Shuffle.some(of: [], most: 500, using: &random).isEmpty)
  }

  @Test func onlySongsNobodyPlacedAreBroughtForward() {
    let plain = PlayQueue(Self.songs("A", "B", "C", "D"))
    #expect(plain.bringNext(plain.id("D")).ids == "A B C D")
    let mixed = plain.shuffle(same)
    #expect(mixed.bringNext(mixed.id("D")).ids == "A D B C")
    #expect(mixed.bringNext(mixed.id("D")).unshuffle().ids == "A B C D")
    #expect(mixed.addToQueue(Self.songs("X")).loose.isEmpty)
    let moved = mixed.move(mixed.id("D"), to: mixed.id("B"))
    #expect(moved.loose.isEmpty)
    #expect(moved.unshuffle().shuffle(same).loose.count == 3)
  }
}
