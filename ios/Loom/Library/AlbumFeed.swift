import Foundation
import LoomCore

/// All the albums of a list, read a page at a time as they are looked at. The first page is kept to
/// have something to show without connection.
@Observable
final class AlbumFeed {
  private(set) var albums: [Album] = []
  private(set) var error: (any Error)?
  private(set) var isLoading = true
  private(set) var hasMore = true
  /// How many there are, once the last page has been read: the server never says it.
  var total: Int? { hasMore ? nil : albums.count }
  /// Changes each time a page is read.
  private(set) var pages = 0

  @ObservationIgnored private let files: AccountFiles
  @ObservationIgnored private let name: String
  @ObservationIgnored private let read: (_ offset: Int) async throws -> AlbumPage
  @ObservationIgnored private let turn = Turn()
  /// As the server gives them, before joining the parts of each one.
  @ObservationIgnored private var all: [Album] = []
  @ObservationIgnored private var known: Set<String> = []
  @ObservationIgnored private var next = 0
  @ObservationIgnored private var openedAt = Date.distantPast

  init(
    _ files: AccountFiles, _ name: String, read: @escaping (_ offset: Int) async throws -> AlbumPage
  ) {
    self.files = files
    self.name = name
    self.read = read
  }

  /// Starts from the first page if it was read long ago.
  func open() async {
    await turn { [self] in
      if !all.isEmpty, (0...Self.lasts).contains(Date.now.timeIntervalSince(openedAt)) { return }
      if albums.isEmpty, let kept: [Album] = await files.read(name) {
        albums = await Self.joined(kept)
      }
      await page(from: 0)
    }
  }

  func more() async {
    await turn { [self] in
      if hasMore { await page(from: next) }
    }
  }

  private func page(from offset: Int) async {
    isLoading = true
    defer { isLoading = false }
    do {
      var page = try await read(offset)
      // Everything in it may be from outside the library.
      while page.albums.isEmpty, let next = page.next { page = try await read(next) }
      if offset == 0 {
        (all, known) = ([], [])
        openedAt = .now
      }
      // Lists change while they are read, so an album can come again in the next page.
      all += page.albums.filter { known.insert($0.id).inserted }
      albums = await Self.joined(all)
      hasMore = page.next != nil
      next = page.next ?? next
      error = nil
      pages += 1
      if offset == 0 { await files.write(all, to: name) }
    } catch {
      self.error = error
    }
  }

  @concurrent private static func joined(_ albums: [Album]) async -> [Album] { albums.joined }

  private static let lasts: TimeInterval = 600
}
