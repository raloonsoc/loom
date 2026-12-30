import Foundation
import LoomCore

/// The music of an account: what the server says, and what is kept of it on the phone.
@Observable
final class Library {
  /// Nil until `openCatalog` has read it.
  private(set) var index: CatalogIndex?
  /// The ids of the songs, albums and artists with a heart.
  private(set) var starred: Set<String> = []

  @ObservationIgnored let files: AccountFiles
  @ObservationIgnored private let client: SubsonicClient
  @ObservationIgnored private let catalogTurn = Turn()
  @ObservationIgnored private let starsTurn = Turn()
  @ObservationIgnored private var hasStars = false

  init(_ client: SubsonicClient, _ files: AccountFiles) {
    self.client = client
    self.files = files
  }

  // MARK: - Albums

  /// The first albums of a list.
  func albums(_ list: AlbumList, size: Int) async throws -> [Album] {
    try await client.albumPage(.sorted(list), size: size).albums.joined
  }

  func album(_ album: Album) async throws -> Album {
    // A short list may not have all the parts.
    let parts = album.ids + (index?.parts[album.id] ?? [])
    let whole = try await client.album(album.id, parts: parts)
    await files.write(whole, to: Self.name(album))
    return whole
  }

  /// Shows what was kept of it, and then what the server says.
  func open(_ album: Album, show: (Album) -> Void) async throws {
    if let kept: Album = await files.read(Self.name(album)) { show(kept) }
    show(try await self.album(album))
  }

  private static func name(_ album: Album) -> String { "album-\(album.id)" }

  // MARK: - Hearts

  /// Reads them only the first time, unless they are wanted `again`.
  func openStars(again: Bool = false) async {
    await starsTurn { [self] in
      if hasStars, !again { return }
      if !hasStars, let kept: Set<String> = await files.read(Self.stars) { starred = kept }
      // Without connection, what was kept is still good.
      _ = try? await favorites()
    }
  }

  func favorites() async throws -> SearchResult {
    var found = try await client.starred()
    found.albums = found.albums.joined
    let stars = Set(found.songs.map(\.id) + found.albums.flatMap(\.ids) + found.artists.map(\.id))
    hasStars = true
    starred = stars
    await files.write(stars, to: Self.stars)
    await files.write(found, to: Self.favorites)
    return found
  }

  /// Shows what was kept of them, and then what the server says.
  func openFavorites(show: (SearchResult) -> Void) async throws {
    if let kept: SearchResult = await files.read(Self.favorites) { show(kept) }
    show(try await favorites())
  }

  // MARK: - Everything

  /// Reads the whole library again if it is older than `age`, in seconds. Without connection, what was
  /// kept is still good.
  func openCatalog(noOlderThan age: TimeInterval) async {
    await catalogTurn { [self] in
      if index == nil, let kept: Catalog = await files.read(Self.catalog) {
        index = await Self.indexed(kept)
      }
      let now = Self.now
      if let index, (0...Int(age * 1000)).contains(now - index.catalog.readAt) { return }
      async let songs = client.allSongs(most: Self.mostSongs)
      async let albums = client.allAlbums()
      async let artists = client.artists()
      guard
        let new = try? await Catalog(songs: songs, albums: albums, artists: artists, readAt: now)
      else { return }
      index = await Self.indexed(new)
      await files.write(new, to: Self.catalog)
    }
  }

  @concurrent private static func indexed(_ catalog: Catalog) async -> CatalogIndex {
    CatalogIndex(catalog)
  }

  private static var now: Int { Int(Date.now.timeIntervalSince1970 * 1000) }
  private static let mostSongs = 30_000
  private static let catalog = "catalog"
  private static let stars = "stars"
  private static let favorites = "favourites"
}
