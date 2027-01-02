import Foundation
import LoomCore

/// What an account was playing, for the next time the app opens.
nonisolated struct SavedQueue: Sendable {
  private struct Place: Codable {
    let id: Int
    let position: TimeInterval
  }

  /// What decides whether the queue of another app is offered.
  struct Handover: Codable {
    /// When something last played here.
    var used: Date?
    /// When the queue that nobody wanted here was left, as the server wrote it.
    var dismissed: String?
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

  func handover() async -> Handover { await files.read(Self.handover) ?? Handover() }

  func write(_ handover: Handover) async { await files.write(handover, to: Self.handover) }

  /// What was playing before going on with the queue of another app.
  func parked() async -> Playback.Snapshot? { await files.read(Self.parked) }

  func park(_ own: Playback.Snapshot?) async {
    if let own { await files.write(own, to: Self.parked) } else { await files.erase(Self.parked) }
  }

  private static let queue = "queue"
  private static let place = "place"
  private static let handover = "handover"
  private static let parked = "parked"
}
