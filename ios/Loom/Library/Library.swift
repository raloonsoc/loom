import Foundation
import LoomCore

/// The music of an account: what the server says, and what is kept of it on the phone.
@Observable
final class Library {
  /// Nil until `openCatalog` has read it.
  private(set) var index: CatalogIndex?
  /// The ids of the songs, albums and artists with a heart.
  private(set) var starred: Set<String> = []
  /// Which of the ones not every server has are here.
  private(set) var sections: Set<LibrarySection> = []

  @ObservationIgnored let files: AccountFiles
  @ObservationIgnored private let client: SubsonicClient
  @ObservationIgnored private let catalogTurn = Turn()
  @ObservationIgnored private let starsTurn = Turn()
  @ObservationIgnored private let sectionsTurn = Turn()
  @ObservationIgnored private var hasStars = false
  /// The hearts the server has, while `starred` may be ahead of it.
  @ObservationIgnored private var savedStars: Set<String> = []
  /// How many changes of each heart the server has not answered.
  @ObservationIgnored private var changingStars: [String: Int] = [:]
  @ObservationIgnored private var feeds: [AlbumSource: AlbumFeed] = [:]

  init(_ client: SubsonicClient, _ files: AccountFiles) {
    self.client = client
    self.files = files
  }

  // MARK: - Albums

  /// The first albums of a list.
  func albums(_ list: AlbumList, size: Int) async throws -> [Album] {
    try await client.albumPage(.sorted(list), size: size).albums.joined
  }

  func feed(_ source: AlbumSource) -> AlbumFeed {
    if let feed = feeds[source] { return feed }
    let feed = AlbumFeed(files, source.key) { [client] in
      try await client.albumPage(source, size: Self.pageSize, offset: $0)
    }
    feeds[source] = feed
    return feed
  }

  func album(_ album: Album) async throws -> Album {
    // A short list may not have all the parts.
    let parts = album.ids + (index?.parts[album.id] ?? [])
    return try await client.album(album.id, parts: parts)
  }

  // MARK: - Pages

  // Each shows what was kept, and then what the server says.

  func open(_ album: Album, show: (Album) -> Void) async throws {
    try await remember("album-\(album.id)", show) { try await self.album(album) }
  }

  func openArtists(show: ([ArtistGroup]) -> Void) async throws {
    try await remember("artists", show) { try await client.artistGroups() }
  }

  func openArtist(_ id: String, show: (Artist) -> Void) async throws {
    try await remember("artist-\(id)", show) { try await artist(id) }
  }

  private func artist(_ id: String) async throws -> Artist {
    var artist = try await client.artist(id)
    artist.albums = artist.albums.joined
    return artist
  }

  func openArtistInfo(_ id: String, show: (ArtistInfo) -> Void) async throws {
    try await remember("info-\(id)", show) { try await client.artistInfo(id) }
  }

  /// The top songs or, if the server knows none, all of them from the newest album.
  func songs(of artist: Artist) async throws -> [Song] {
    let top = try await client.topSongs(of: artist.name, count: Self.topSongs)
    if !top.isEmpty { return top }
    let albums = try await self.artist(artist.id).newestFirst
    return try await withThrowingTaskGroup { group in
      for (place, album) in albums.enumerated() {
        group.addTask { (place, try await self.album(album).songs) }
      }
      var songs = [[Song]](repeating: [], count: albums.count)
      for try await (place, found) in group { songs[place] = found }
      return songs.flatMap(\.self)
    }
  }

  func mix(of artist: Artist) async throws -> [Song] {
    try await client.mix(ofArtist: artist.id, count: Self.mixSize)
  }

  func openTopSongs(of artist: Artist, show: ([Song]) -> Void) async throws {
    try await remember("top-\(artist.id)", show) {
      try await client.topSongs(of: artist.name, count: Self.topSongs)
    }
  }

  func openGenres(show: ([Genre]) -> Void) async throws {
    try await remember("genres", show) { try await client.genres() }
  }

  /// Nil for the folders everything else is in.
  func openFolder(_ id: String?, show: (FolderContents) -> Void) async throws {
    try await remember(id.map { "folder-\($0)" } ?? "folders", show) {
      guard let id else { return try await client.folderIndex() }
      return try await client.folder(id)
    }
  }

  func openFavorites(show: (SearchResult) -> Void) async throws {
    try await remember("favourites", show) {
      try await starsTurn { [self] in try await favorites() }
    }
  }

  /// An album with its songs, that can then be opened without connection.
  func keep(_ album: Album) async throws -> Album {
    let whole = try await self.album(album)
    await files.write(whole, to: "album-\(album.id)")
    return whole
  }

  private func remember<Content: Codable & Equatable & Sendable>(
    _ name: String, _ show: (Content) -> Void, _ ask: () async throws -> Content
  ) async throws {
    let kept: Content? = await files.read(name)
    if let kept { show(kept) }
    let new = try await ask()
    if new == kept { return }
    show(new)
    await files.write(new, to: name)
  }

  /// Once the server has a section, it is not asked again.
  func openSections() async {
    await sectionsTurn { [self] in
      if sections.isEmpty { sections = await files.read(Self.sections) ?? [] }
      let missing = LibrarySection.optional.subtracting(sections)
      let found = await withTaskGroup { [client] group in
        for section in missing {
          group.addTask { (try? await client.has(section)) == true ? section : nil }
        }
        var found: Set<LibrarySection> = []
        for await section in group { if let section { found.insert(section) } }
        return found
      }
      if found.isEmpty { return }
      sections.formUnion(found)
      await files.write(sections, to: Self.sections)
    }
  }

  // MARK: - Radio and podcasts

  func openStations(show: ([Song]) -> Void) async throws {
    try await remember("stations", show) { try await client.stations() }
  }

  func openShows(show: ([Show]) -> Void) async throws {
    try await remember("shows", show) { try await client.shows() }
  }

  func openNewEpisodes(show: ([Episode]) -> Void) async throws {
    try await remember("episodes", show) {
      try await client.newestEpisodes(count: Self.newEpisodes)
    }
  }

  func openEpisodes(of id: String, show: ([Episode]) -> Void) async throws {
    try await remember("show-\(id)", show) { try await client.episodes(of: id) }
  }

  // MARK: - Lyrics

  /// Those kept on the phone are asked for again now and then if they lack the time of each word: the
  /// server may have found it since. Having none is not remembered.
  func lyrics(of song: Song) async throws -> Lyrics? {
    if !song.isMusic { return nil }
    let name = "lyrics-\(song.id)"
    let kept: Lyrics? = await files.read(name)
    if let kept {
      let age = await files.age(of: name) ?? .infinity
      if kept.hasWords || age < 6 * Self.hour { return kept }
    }
    do {
      guard let new = try await client.lyrics(of: song), !new.isEmpty else { return kept }
      await files.write(new, to: name)
      return new
    } catch {
      if let kept { return kept }
      throw error
    }
  }

  // MARK: - Hearts

  /// Reads them only the first time, unless they are wanted `again`.
  func openStars(again: Bool = false) async {
    await starsTurn { [self] in
      if hasStars, !again { return }
      if !hasStars, let kept: Set<String> = await files.read(Self.stars) { showStars(kept) }
      // Without connection, what was kept is still good.
      _ = try? await favorites()
    }
  }

  private func favorites() async throws -> SearchResult {
    var found = try await client.starred()
    found.albums = found.albums.joined
    let stars = Set(found.songs.map(\.id) + found.albums.flatMap(\.ids) + found.artists.map(\.id))
    hasStars = true
    showStars(stars)
    await files.write(stars, to: Self.stars)
    return found
  }

  private func showStars(_ saved: Set<String>) {
    savedStars = saved
    // The server does not know yet about those being changed.
    let changing = Set(changingStars.keys)
    starred = saved.subtracting(changing).union(starred.intersection(changing))
  }

  func isStarred(_ album: Album) -> Bool { !starred.isDisjoint(with: album.ids) }

  /// Shown at once, and back to how it was if the server refuses it.
  func setStarred(_ id: String, _ kind: StarKind, _ on: Bool) async throws {
    starred.set(id, on)
    changingStars[id, default: 0] += 1
    try await starsTurn { [self] in
      do {
        try await client.setStarred(id, kind, on)
        savedStars.set(id, on)
        endStar(id)
        await files.write(savedStars, to: Self.stars)
      } catch {
        endStar(id)
        starred.set(id, savedStars.contains(id))
        throw error
      }
    }
  }

  private func endStar(_ id: String) {
    let left = (changingStars[id] ?? 1) - 1
    changingStars[id] = left > 0 ? left : nil
  }

  /// The server may have a heart in several parts of an album.
  func setStarred(_ album: Album, _ on: Bool) async throws {
    let ids = on ? [album.id] : album.ids.filter(starred.contains)
    for id in ids { try await setStarred(id, .album, on) }
  }

  // MARK: - Everything

  /// Reads the whole library again if it is older than `age`, in seconds. Without connection, what was
  /// kept is still good.
  func openCatalog(noOlderThan age: TimeInterval? = nil) async {
    await catalogTurn { [self] in
      if index == nil, let kept: Catalog = await files.read(Self.catalog) {
        index = await Self.indexed(kept)
      }
      let connection = await Connection.current()
      let isDear = connection.isExpensive || connection.isConstrained
      let usual = isDear ? 6 * Self.hour : Self.hour / 6
      let age = age ?? usual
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

  /// What was kept is good enough. Nil if there is nothing yet and the server does not answer.
  func allSongs() async -> [Song]? {
    if index == nil { await openCatalog() }
    return index?.catalog.songs
  }

  // MARK: - Search

  @concurrent func find(_ text: String) async -> Found { await index?.find(text) ?? Found() }

  func search(_ text: String) async throws -> SearchResult { try await client.search(text) }

  /// What the phone found, with what the server adds.
  func adding(_ more: SearchResult, to found: Found) -> Found {
    index?.add(more, to: found) ?? found.adding(more)
  }

  @concurrent private static func indexed(_ catalog: Catalog) async -> CatalogIndex {
    CatalogIndex(catalog)
  }

  private static var now: Int { Int(Date.now.timeIntervalSince1970 * 1000) }
  private static let hour: TimeInterval = 3600
  private static let mostSongs = 30_000
  private static let newEpisodes = 10
  private static let topSongs = 50
  private static let mixSize = 50
  private nonisolated static let pageSize = 100
  private static let catalog = "catalog"
  private static let stars = "stars"
  private static let sections = "sections"
}

extension Set {
  fileprivate mutating func set(_ member: Element, _ isIn: Bool) {
    if isIn { insert(member) } else { remove(member) }
  }
}
