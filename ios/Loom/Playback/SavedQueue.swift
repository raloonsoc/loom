import Foundation
import LoomCore

/// What an account was playing, for the next time the app opens.
nonisolated struct SavedQueue: Sendable {
  private struct Place: Codable {
    let id: Int
    let position: TimeInterval
  }

  private let files: AccountFiles

  init(_ files: AccountFiles) { self.files = files }

  func read() async -> (queue: PlayQueue, position: TimeInterval)? {
    guard let queue: PlayQueue = await files.read(Self.queue), let current = queue.current
    else { return nil }
    // It is written far more often than the queue, and may be of another song.
    let place: Place? = await files.read(Self.place)
    return (queue, place?.id == current.id ? place?.position ?? 0 : 0)
  }

  func write(_ queue: PlayQueue) async { await files.write(queue, to: Self.queue) }

  func write(_ position: TimeInterval, of id: Int) async {
    await files.write(Place(id: id, position: position), to: Self.place)
  }

  private static let queue = "queue"
  private static let place = "place"
}
