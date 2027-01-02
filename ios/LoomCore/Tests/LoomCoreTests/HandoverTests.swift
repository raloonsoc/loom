import Foundation
import Testing

@testable import LoomCore

struct HandoverTests {
  private let songs = ["a", "b", "c"].map { Song(id: $0) }
  private let noon = Date(timeIntervalSince1970: 1_800_000_000)
  private let afterNoon = "2027-01-15T08:00:01.123456789Z"

  private func left(_ changed: String?, by app: String? = "loom") -> ServerQueue {
    ServerQueue(current: "b", position: 65_400, changed: changed, changedBy: app, songs: songs)
  }

  private func isNews(
    _ queue: ServerQueue, dismissed: String? = nil, here: PlayQueue = PlayQueue(), at: Double = 0
  ) -> Bool {
    queue.isNews(since: noon, dismissed: dismissed, here: here, at: at)
  }

  @Test func offersWhatAnotherAppLeftLater() {
    #expect(isNews(left(afterNoon)))
    #expect(isNews(left("2027-01-15T09:00:01+01:00")))
    #expect(left(afterNoon).isNews(since: nil, dismissed: nil, here: PlayQueue(), at: 0))
  }

  @Test func doesNotOfferWhatIsOlderThanTheLastUseHere() {
    #expect(!isNews(left("2027-01-15T07:59:59Z")))
    #expect(!isNews(left("2027-01-15T08:00:00Z")))
  }

  @Test func doesNotOfferWhatNobodyKnowsWhenOrWhoLeft() {
    #expect(!isNews(left(nil)))
    #expect(!isNews(left("yesterday")))
    #expect(!isNews(left(afterNoon, by: nil)))
  }

  @Test func doesNotOfferItsOwn() {
    #expect(!isNews(left(afterNoon, by: "loom-ios")))
  }

  @Test func offersADismissedOneAgainOnlyWhenItChanges() {
    #expect(!isNews(left(afterNoon), dismissed: afterNoon))
    #expect(isNews(left("2027-01-15T08:30:00Z"), dismissed: afterNoon))
  }

  /// The desktop saves again under its name what it finds on opening.
  @Test func doesNotOfferWhatIsAlreadyHere() {
    let here = PlayQueue(songs, start: 1)
    #expect(!isNews(left(afterNoon), here: here, at: 65.4))
    #expect(!isNews(left(afterNoon), here: here, at: 65))
    #expect(isNews(left(afterNoon), here: here, at: 70))
    #expect(isNews(left(afterNoon), here: PlayQueue(songs, start: 2), at: 65.4))
    #expect(isNews(left(afterNoon), here: PlayQueue(songs.dropLast(), start: 1), at: 65.4))
  }

  @Test func aStationInTheQueueIsNotADifference() {
    let station = Song(id: "station:1", stream: "https://a.example/jazz")
    #expect(!isNews(left(afterNoon), here: PlayQueue([station] + songs, start: 2), at: 65.4))
  }

  @Test func goesOnFromTheSameSong() {
    let queue = PlayQueue(left(afterNoon), repeats: .all)
    #expect(queue.items.map(\.song) == songs && queue.current?.song.id == "b")
    #expect(queue.repeats == .all && queue.source == nil && !queue.isShuffled)
  }

  @Test func showsTheSongToGoOnWith() {
    #expect(left(afterNoon).song?.id == "b")
    var queue = left(afterNoon)
    queue.current = nil
    #expect(queue.song?.id == "a")
  }

  @Test(arguments: [
    ("loom-android", "Loom on Android"), ("loom-ios", "Loom on iPhone"),
    ("loom", "Loom on your computer"), ("Loom", "Loom on your computer"),
    ("feishin", "Feishin"), ("NavidromeUI", "NavidromeUI"), (nil, "another app"),
  ])
  func saysWhereItComesFrom(app: String?, name: String) {
    #expect(left(afterNoon, by: app).origin == name)
  }
}
