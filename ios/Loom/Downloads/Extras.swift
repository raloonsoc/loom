import LoomCore
import UIKit

/// Brings the covers and the lyrics of what is downloaded, so that nothing is missing without connection.
final class Extras {
  private let library: Library
  private let covers: Covers
  private var working: Task<Void, Never>?
  /// The songs that have theirs.
  private var done: Set<String>?

  init(_ library: Library, _ covers: Covers) {
    self.library = library
    self.covers = covers
  }

  isolated deinit { working?.cancel() }

  /// Goes on where it was if it is asked again.
  func bring(_ wanted: WantedDownloads) {
    working?.cancel()
    if wanted.lists.isEmpty { return }
    let task = Task { [weak self] in
      try? await self?.work(wanted)
      return
    }
    working = task
    // Some more time if someone locks the screen meanwhile. iOS closes the app if it takes too long.
    let more = UIApplication.shared.beginBackgroundTask { task.cancel() }
    Task {
      await task.value
      UIApplication.shared.endBackgroundTask(more)
    }
  }

  func stop() { working?.cancel() }

  /// Stops when there is no connection.
  private func work(_ wanted: WantedDownloads) async throws {
    for list in wanted.lists {
      guard let cover = list.coverArt else { continue }
      for size in [Covers.Size.small, .medium, .large] { try await covers.keep(cover, size) }
    }
    var done = self.done ?? []
    if self.done == nil { done = await library.files.read(Self.name) ?? [] }
    self.done = done
    let missing = wanted.lists.flatMap(\.songs).filter { done.insert($0.id).inserted }
    for start in stride(from: 0, to: missing.count, by: Self.atOnce) {
      let some = missing[start...].prefix(Self.atOnce)
      try await withThrowingTaskGroup { group in
        for song in some { group.addTask { try await self.bring(song) } }
        try await group.waitForAll()
      }
      self.done?.formUnion(some.map(\.id))
      let isLast = start + Self.atOnce >= missing.count
      if isLast || start.isMultiple(of: Self.atOnce * 10) {
        await library.files.write(self.done ?? [], to: Self.name)
      }
    }
  }

  private func bring(_ song: Song) async throws {
    if let cover = song.coverArt {
      try await covers.keep(cover, .small)
      try await covers.keep(cover, .large)
    }
    do { _ = try await library.lyrics(of: song) } catch is ServerError {}
  }

  private static let atOnce = 4
  private static let name = "downloadExtras"
}
