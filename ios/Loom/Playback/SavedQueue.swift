import Foundation
import LoomCore
import OSLog

/// What an account was playing, for the next time the app opens.
actor SavedQueue {
  private struct Place: Codable {
    let id: Int
    let position: TimeInterval
  }

  private let folder: URL
  private var isErased = false

  init(_ account: UUID, in root: URL = .applicationSupportDirectory) {
    folder = root.appending(components: "Accounts", account.uuidString)
  }

  func read() -> (queue: PlayQueue, position: TimeInterval)? {
    guard let queue: PlayQueue = read(Self.queue), let current = queue.current else { return nil }
    // It is written far more often than the queue, and may be of another song.
    let place: Place? = read(Self.place)
    return (queue, place?.id == current.id ? place?.position ?? 0 : 0)
  }

  func write(_ queue: PlayQueue) { write(queue, to: Self.queue) }

  func write(_ position: TimeInterval, of id: Int) {
    write(Place(id: id, position: position), to: Self.place)
  }

  func erase() {
    isErased = true
    try? FileManager.default.removeItem(at: folder)
  }

  private func read<Content: Decodable>(_ name: String) -> Content? {
    guard let data = try? Data(contentsOf: folder.appending(component: name)) else { return nil }
    return try? JSONDecoder().decode(Content.self, from: data)
  }

  private func write(_ content: some Encodable, to name: String) {
    if isErased { return }
    do {
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      try JSONEncoder().encode(content).write(
        to: folder.appending(component: name), options: .atomic)
    } catch {
      Self.log.error("What is playing cannot be saved: \(error)")
    }
  }

  private static let queue = "queue.json"
  private static let place = "place.json"
  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "SavedQueue")
}
