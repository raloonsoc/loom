/// Every song, album and artist of the server, kept on the phone to search them.
public struct Catalog: Hashable, Codable, Sendable {
  public var songs: [Song]
  public var albums: [Album]
  public var artists: [Artist]
  /// In milliseconds since 1970.
  public var readAt: Int

  public init(
    songs: [Song] = [], albums: [Album] = [], artists: [Artist] = [], readAt: Int = 0
  ) {
    self.songs = songs
    self.albums = albums
    self.artists = artists
    self.readAt = readAt
  }
}

/// What the phone knows, first, and then whatever else the server adds.
public struct CatalogIndex: Sendable {
  public let catalog: Catalog
  /// One per album, also those the server has split.
  public let albums: [Album]
  /// For each album the server has split, the ids of all its parts.
  public let parts: [String: [String]]
  private let known: Set<String>
  /// The albums as they are shown, by the id of each of their parts.
  private let whole: [String: Album]
  private let songIndex: SearchIndex<Song>
  private let albumIndex: SearchIndex<Album>
  private let artistIndex: SearchIndex<Artist>

  /// Of each kind.
  private static let most = 60

  public init(_ catalog: Catalog = Catalog()) {
    self.catalog = catalog
    albums = catalog.albums.joined
    known = Set(catalog.songs.map(\.id) + catalog.albums.map(\.id) + catalog.artists.map(\.id))
    whole = albums.reduce(into: [:]) { whole, album in
      for id in album.ids { whole[id] = album }
    }
    parts = whole.compactMapValues { $0.parts.isEmpty ? nil : $0.parts }
    songIndex = LoomCore.songIndex(catalog.songs)
    // Each part is searched by its own artists.
    albumIndex = LoomCore.albumIndex(catalog.albums)
    artistIndex = LoomCore.artistIndex(catalog.artists)
  }

  /// The id of the album that a part is shown in.
  public func albumOf(_ id: String) -> String { whole[id]?.id ?? id }

  public func find(_ query: String) -> Found {
    let songs = songIndex.find(query, limit: Self.most)
    let albums = albumIndex.find(query)
    let artists = artistIndex.find(query, limit: Self.most)
    let others = max(albums.first?.score ?? 0, artists.first?.score ?? 0)
    let shown = albums.compactMap { whole[$0.item.id] }.unique(by: \.id).prefix(Self.most)
    return Found(
      result: SearchResult(
        artists: artists.map(\.item), albums: Array(shown), songs: songs.map(\.item)),
      songsFirst: songs.first?.score ?? 0 > others)
  }

  /// Adds what the server found, except what is known here and was not a match: servers also look inside words.
  public func add(_ more: SearchResult, to found: Found) -> Found {
    if found.result.isEmpty { return found.adding(more) }
    return found.adding(
      SearchResult(
        artists: more.artists.filter { !known.contains($0.id) },
        albums: more.albums.filter { !known.contains($0.id) },
        songs: more.songs.filter { !known.contains($0.id) }))
  }
}

/// The one thing of a search that fits best.
public enum Top: Hashable, Sendable {
  case artist(Artist)
  case album(Album)
  case song(Song)
}

extension SearchResult {
  /// Nil when nothing here is called like that: a server may also find things by what is not shown.
  public func top(for query: String) -> Top? {
    var best: (score: Int, top: Top)?
    /// On a tie, the first one stays.
    func suggest<Item>(_ index: SearchIndex<Item>, _ top: (Item) -> Top) {
      guard let hit = index.find(query, limit: 1).first, hit.score > best?.score ?? 0 else {
        return
      }
      best = (hit.score, top(hit.item))
    }
    suggest(artistIndex(artists), Top.artist)
    suggest(albumIndex(albums), Top.album)
    suggest(songIndex(songs), Top.song)
    return best?.top
  }
}

public struct Found: Hashable, Sendable {
  public private(set) var result = SearchResult()
  public private(set) var songsFirst = false

  public init() {}

  init(result: SearchResult, songsFirst: Bool = false) {
    self.result = result
    self.songsFirst = songsFirst
  }

  public func adding(_ more: SearchResult) -> Found {
    let known = Set(result.albums.flatMap(\.ids))
    let onlySongs = !more.songs.isEmpty && more.artists.isEmpty && more.albums.isEmpty
    return Found(
      result: SearchResult(
        artists: (result.artists + more.artists).unique(by: \.id),
        albums: (result.albums + more.albums.filter { !known.contains($0.id) }.unique(by: \.id))
          .joined,
        songs: (result.songs + more.songs).unique(by: \.id)),
      songsFirst: songsFirst || (result.isEmpty && onlySongs))
  }
}
