import Foundation

/// Going on here with what was playing in another app.
extension ServerQueue {
  /// Who left it, as people call it.
  public var origin: String {
    switch changedBy?.lowercased() {
    case "loom-android": "Loom on Android"
    case SubsonicClient.name: "Loom on iPhone"
    case "loom": "Loom on your computer"
    default: changedBy.map { $0.prefix(1).uppercased() + $0.dropFirst() } ?? "another app"
    }
  }

  /// Where to go on.
  public var song: Song? { songs.first { $0.id == current } ?? songs.first }

  /// Whether someone may want to go on with it here. `used` is when this app last played something, and
  /// `dismissed` is when the queue that nobody wanted was left.
  public func isNews(
    since used: Date?, dismissed: String?, here: PlayQueue, at position: TimeInterval
  ) -> Bool {
    guard isFromAnotherApp, changed != dismissed, let left = date(changed) else { return false }
    return left > used ?? .distantPast && !isSame(as: here, at: position)
  }

  /// An app that only opens and closes leaves the queue as it was, under its own name.
  func isSame(as queue: PlayQueue, at seconds: TimeInterval) -> Bool {
    queue.current?.song.id == current
      && queue.items.map(\.song).filter { !$0.isLive }.map(\.id) == songs.map(\.id)
      && abs(TimeInterval(position) / 1000 - seconds) < 1
  }
}

extension PlayQueue {
  public init(_ other: ServerQueue, repeats: Repeat) {
    self.init(other.songs, start: other.currentIndex, repeats: repeats)
  }
}
