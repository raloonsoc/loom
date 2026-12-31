import Foundation

/// The server answered, but said no.
public struct ServerError: Error, Hashable, LocalizedError {
  /// The one of Subsonic, or the one of HTTP below zero.
  public let code: Int
  public let message: String

  public var isBadLogin: Bool { (40...44).contains(code) }
  public var errorDescription: String? { message }
}

public enum StarKind: String, Sendable {
  case song = "id"
  case album = "albumId"
  case artist = "artistId"
}

/// Talks to a server. It keeps the token of the session, never the password.
public final class SubsonicClient: Sendable, CustomStringConvertible, CustomReflectable {
  /// Not `loom`: that is the desktop app, and its queue would pass for this one's.
  static let name = "loom-ios"
  private static let version = "1.16.1"
  private static let mostInAddress = 40
  private static let mostPerChange = 200
  static let usualWait: TimeInterval = 30
  /// Joining two songs or changing a cover can take the server a while.
  static let longWait: TimeInterval = 180

  typealias Parameters = [(String, String)]

  private let base: URL
  let session: URLSession
  let login: Parameters

  public init(
    server: ServerAddress, user: String, password: String,
    configuration: URLSessionConfiguration = .ephemeral
  ) {
    base = server.url
    // The same address is asked for again to see what has changed.
    configuration.urlCache = nil
    configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
    session = URLSession(configuration: configuration)
    let salt = (0..<8).map { _ in String(format: "%02x", UInt8.random(in: 0...255)) }.joined()
    login = [
      ("u", user), ("t", md5(password + salt)), ("s", salt), ("v", Self.version), ("c", Self.name),
    ]
  }

  deinit { session.finishTasksAndInvalidate() }

  public var description: String { "SubsonicClient([REDACTED])" }
  public var customMirror: Mirror { Mirror(self, children: []) }

  // MARK: - Addresses for the player and the pictures

  public func streamURL(_ id: String) -> URL { address("rest/stream", login + [("id", id)]) }

  /// The server converts the song to Opus while it is heard. Many cannot jump within it, and send it from
  /// another second if they are asked with `timeOffset`, as long as `canStartAnywhere`.
  public func streamURL(_ id: String, kbps: Int) -> URL {
    address(
      "rest/stream",
      login + [("id", id), ("format", "opus"), ("maxBitRate", String(kbps))])
  }

  public func canStartAnywhere() async throws -> Bool {
    let known = try await unlessRefused { () -> [Wire.Extension]? in
      try await ask("getOpenSubsonicExtensions", for: "openSubsonicExtensions")
    }
    return known?.contains { $0.name == "transcodeOffset" } ?? false
  }

  public func downloadURL(_ id: String) -> URL { address("rest/download", login + [("id", id)]) }

  public func coverURL(_ id: String, size: Int) -> URL {
    address("rest/getCoverArt", login + [("id", id), ("size", String(size))])
  }

  // MARK: - Playlists

  public func ping() async throws { try await tell("ping") }

  public func playlists() async throws -> [Playlist] {
    let all: Wire.Playlists? = try await ask("getPlaylists", for: "playlists")
    return all?.playlist ?? []
  }

  public func playlist(_ id: String) async throws -> Playlist {
    var list = try await wholePlaylist(id)
    list.songs = list.songs.inLibrary
    return list
  }

  private func wholePlaylist(_ id: String) async throws -> Playlist {
    try await need("getPlaylist", for: "playlist", [("id", id)])
  }

  public func createPlaylist(_ name: String, songs: [String]) async throws -> Playlist? {
    try await ask(
      "createPlaylist", for: "playlist", [("name", name)] + songs.map { ("songId", $0) })
  }

  public func renamePlaylist(_ id: String, to name: String) async throws {
    try await tell("updatePlaylist", [("playlistId", id), ("name", name)])
  }

  public func add(_ songs: [String], toPlaylist id: String) async throws {
    for start in stride(from: 0, to: songs.count, by: Self.mostPerChange) {
      let some = songs[start...].prefix(Self.mostPerChange)
      try await tell("updatePlaylist", [("playlistId", id)] + some.map { ("songIdToAdd", $0) })
    }
  }

  /// `index` is where `song` was seen in the playlist; the list is read again in case it moved.
  public func remove(_ song: String, at index: Int, fromPlaylist id: String) async throws {
    // The server counts every song, also the ones that are not shown.
    let shown = try await wholePlaylist(id).songs.enumerated().filter {
      isInLibrary($0.element.id)
    }
    let seen = shown.indices.contains(index) && shown[index].element.id == song
    guard let place = seen ? shown[index] : shown.first(where: { $0.element.id == song }) else {
      return
    }
    try await tell(
      "updatePlaylist", [("playlistId", id), ("songIndexToRemove", String(place.offset))])
  }

  /// Moves the song at `index` to `place` in a playlist whose songs were `seen` in that order.
  public func move(
    _ index: Int, to place: Int, in seen: [String], ofPlaylist id: String
  ) async throws {
    var all = try await wholePlaylist(id).songs.map(\.id)
    let shown = all.indices.filter { isInLibrary(all[$0]) }
    // The whole list is sent, so what another device did in the meantime would be lost.
    guard shown.map({ all[$0] }) == seen, seen.indices.contains(index),
      seen.indices.contains(place)
    else { throw ServerError(code: 0, message: "The playlist has changed on the server") }
    var new = seen
    new.insert(new.remove(at: index), at: place)
    for (at, song) in zip(shown, new) { all[at] = song }
    try await tell("createPlaylist", [("playlistId", id)] + all.map { ("songId", $0) })
  }

  public func deletePlaylist(_ id: String) async throws {
    try await tell("deletePlaylist", [("id", id)])
  }

  // MARK: - Library

  /// The albums from `offset` on. What is left out here still counts for the server.
  public func albumPage(
    _ source: AlbumSource, size: Int, offset: Int = 0
  ) async throws -> AlbumPage {
    let page: Wire.Albums? = try await ask(
      "getAlbumList2", for: "albumList2",
      source.parameters + [("size", String(size)), ("offset", String(offset))])
    let albums = page?.album ?? []
    return AlbumPage(
      albums: albums.inLibrary, next: albums.count >= size ? offset + albums.count : nil)
  }

  public func album(_ id: String) async throws -> Album {
    let album: Album = try await need("getAlbum", for: "album", [("id", id)])
    return album.onlyLibrary
  }

  /// An album the server may have split, with the songs of all its `parts`.
  public func album(_ id: String, parts: [String]) async throws -> Album {
    let first = try await album(id)
    let others = try await withThrowingTaskGroup { group in
      for part in Set(parts) where part != id {
        // Nil if it is no longer there.
        group.addTask { try await self.unlessRefused { try await self.album(part) } }
      }
      return try await group.reduce(into: []) { $0 += [$1].compactMap(\.self) }
    }
    return wholeAlbum([first] + others)
  }

  public func genres() async throws -> [Genre] {
    let all: Wire.Genres? = try await ask("getGenres", for: "genres")
    return all?.genre?.filter { !$0.name.isBlank } ?? []
  }

  public func artists() async throws -> [Artist] { try await artistGroups().flatMap(\.artists) }

  /// By letter, as the server sorts them: it may leave out the "The" of their names.
  public func artistGroups() async throws -> [ArtistGroup] {
    let all: Wire.Artists? = try await ask("getArtists", for: "artists")
    return (all?.index ?? []).map {
      ArtistGroup(name: $0.name ?? "", artists: ($0.artist ?? []).inLibrary)
    }.filter { !$0.artists.isEmpty }
  }

  public func artist(_ id: String) async throws -> Artist {
    let artist: Artist = try await need("getArtist", for: "artist", [("id", id)])
    return artist.onlyLibrary
  }

  /// Not every server knows this, so failing to answer is the same as having none.
  public func topSongs(of artist: String, count: Int) async throws -> [Song] {
    let top: Wire.TopSongs? = try await unlessRefused {
      try await ask("getTopSongs", for: "topSongs", [("artist", artist), ("count", String(count))])
    }
    return top?.song?.inLibrary ?? []
  }

  /// Not every server knows this either.
  public func artistInfo(_ id: String) async throws -> ArtistInfo {
    let info: Wire.ArtistInfo? = try await unlessRefused {
      try await ask("getArtistInfo2", for: "artistInfo2", [("id", id)])
    }
    guard let info else { return ArtistInfo() }
    let text = plainText(info.biography ?? "")
    let similar = (info.similarArtist ?? []).compactMap(\.artist).inLibrary
    return ArtistInfo(text: text.isEmpty ? nil : text, similar: similar)
  }

  /// Songs of the artist and of others like them. Not every server knows this either.
  public func mix(ofArtist id: String, count: Int) async throws -> [Song] {
    let mix: Wire.SimilarSongs? = try await unlessRefused {
      try await ask(
        "getSimilarSongs2", for: "similarSongs2", [("id", id), ("count", String(count))])
    }
    return mix?.song?.inLibrary ?? []
  }

  public func starred() async throws -> SearchResult {
    let all: SearchResult? = try await ask("getStarred2", for: "starred2")
    return all?.onlyLibrary ?? SearchResult()
  }

  public func search(_ query: String) async throws -> SearchResult {
    try await search(query, artists: 6, albums: 10, songs: 40).onlyLibrary
  }

  private func search(
    _ query: String, artists: Int, albums: Int, songs: Int, offset: Int = 0
  ) async throws -> SearchResult {
    let found: SearchResult? = try await ask(
      "search3", for: "searchResult3",
      [
        ("query", query), ("artistCount", String(artists)), ("albumCount", String(albums)),
        ("songCount", String(songs)), ("songOffset", String(offset)),
      ])
    return found ?? SearchResult()
  }

  /// The whole library, a `page` at a time: an empty search finds everything.
  public func allSongs(most: Int, page: Int = 500) async throws -> [Song] {
    var songs: [Song] = []
    // The server also counts what is left out here.
    while songs.count < most {
      let some = try await search("", artists: 0, albums: 0, songs: page, offset: songs.count).songs
      songs += some
      if some.count < page { break }
    }
    return songs.inLibrary
  }

  /// Every album, a `page` at a time.
  public func allAlbums(page: Int = 500) async throws -> [Album] {
    var albums: [Album] = []
    var next: Int? = 0
    while let offset = next {
      let some = try await albumPage(.sorted(.name), size: page, offset: offset)
      albums += some.albums
      next = some.next
    }
    return albums
  }

  public func setStarred(_ id: String, _ kind: StarKind, _ on: Bool) async throws {
    try await tell(on ? "star" : "unstar", [(kind.rawValue, id)])
  }

  // MARK: - Folders, radio and podcasts

  /// The folders everything else is in.
  public func folderIndex() async throws -> FolderContents {
    let root: Wire.Indexes? = try await ask("getIndexes", for: "indexes")
    var contents = Wire.contents(root?.child)
    contents.folders = (root?.index?.flatMap { $0.artist ?? [] } ?? []) + contents.folders
    return contents
  }

  public func folder(_ id: String) async throws -> FolderContents {
    let folder: Wire.Directory = try await need(
      "getMusicDirectory", for: "directory", [("id", id)])
    return Wire.contents(folder.child)
  }

  /// Not every server has the `LibrarySection.optional` ones.
  public func has(_ section: LibrarySection) async throws -> Bool {
    try await unlessRefused {
      switch section {
      case .folders: _ = try await folderIndex()
      case .radio: _ = try await stations()
      case .podcasts: _ = try await shows()
      default: break
      }
      return true
    } ?? false
  }

  public func stations() async throws -> [Song] {
    let radio: Wire.Radio? = try await ask(
      "getInternetRadioStations", for: "internetRadioStations")
    return radio?.internetRadioStation?.compactMap(\.song) ?? []
  }

  public func shows() async throws -> [Show] {
    try await channels([("includeEpisodes", "false")]).map(\.show)
  }

  /// The newest first.
  public func episodes(of show: String) async throws -> [Episode] {
    try await channels([("id", show), ("includeEpisodes", "true")])
      .flatMap { channel in
        channel.episode.map { $0.episode(of: channel.id).from([channel.show]) }
      }
      .map { ($0, date($0.published) ?? .distantPast) }.sorted { $0.1 > $1.1 }.map(\.0)
  }

  /// Not every server that has podcasts knows this.
  public func newestEpisodes(count: Int) async throws -> [Episode] {
    let newest: Wire.Channel? = try await unlessRefused {
      try await ask("getNewestPodcasts", for: "newestPodcasts", [("count", String(count))])
    }
    return newest?.episode.map { $0.episode(of: nil) } ?? []
  }

  private func channels(_ parameters: Parameters) async throws -> [Wire.Channel] {
    let podcasts: Wire.Podcasts? = try await ask("getPodcasts", for: "podcasts", parameters)
    return podcasts?.channel ?? []
  }

  // MARK: - Listening

  /// `time` is in milliseconds since 1970.
  public func scrobble(_ song: Song, time: Int, submission: Bool) async throws {
    if song.isLive { return }
    try await tell(
      "scrobble", [("id", song.id), ("time", String(time)), ("submission", String(submission))])
  }

  public func playQueue() async throws -> ServerQueue? {
    let saved: ServerQueue? = try await ask("getPlayQueue", for: "playQueue")
    return saved.map(\.onlyLibrary).flatMap { $0.songs.isEmpty ? nil : $0 }
  }

  /// `position` is in milliseconds.
  public func savePlayQueue(_ queue: PlayQueue, position: Int) async throws {
    guard let current = queue.current?.song, !current.isLive else { return }
    let songs = queue.items.map(\.song).filter { !$0.isLive }
    try await tell(
      "savePlayQueue",
      [("current", current.id), ("position", String(position))] + songs.map { ("id", $0.id) })
  }

  public func lyrics(of song: Song) async throws -> Lyrics? {
    let list: Wire.LyricsList? = try await unlessRefused {
      try await ask(
        "getLyricsBySongId", for: "lyricsList", [("id", song.id), ("enhanced", "true")])
    }
    let main = list?.structuredLyrics?.filter { $0.kind == nil || $0.kind == "main" } ?? []
    if let best = main.first(where: \.isSynced) ?? main.first { return best.lyrics }
    let plain: Wire.PlainLyrics? = try await ask(
      "getLyrics", for: "lyrics", [("artist", song.artist ?? ""), ("title", song.title)])
    return plain?.value.flatMap { $0.isBlank ? nil : Lyrics.parse($0) }
  }

  // MARK: - Requests

  /// What the server says under `key`, if it says anything.
  private func ask<Answer: Decodable>(
    _ endpoint: String, for key: String, _ parameters: Parameters = []
  ) async throws -> Answer? {
    let all = login + [("f", "json")] + parameters
    let path = "rest/\(endpoint)"
    var request = URLRequest(url: address(path))
    // Long lists of ids do not fit in an address.
    if parameters.count > Self.mostInAddress {
      request.httpMethod = "POST"
      request.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
      request.httpBody = Data(encoded(all).utf8)
    } else {
      request.url = address(path, all)
    }
    let body = try await execute(request)
    do {
      return try JSONDecoder().decode(Reply<Answer>.self, from: body, configuration: key).answer
    } catch is DecodingError {
      throw ServerError(code: -1, message: "This address is not a Subsonic server")
    }
  }

  private func need<Answer: Decodable>(
    _ endpoint: String, for key: String, _ parameters: Parameters
  ) async throws -> Answer {
    guard let answer: Answer = try await ask(endpoint, for: key, parameters) else {
      throw ServerError(code: 0, message: "The server sent an incomplete answer")
    }
    return answer
  }

  private func tell(_ endpoint: String, _ parameters: Parameters = []) async throws {
    let _: Wire.Nothing? = try await ask(endpoint, for: "", parameters)
  }

  /// Nil when the server says no, but not when there is no connection.
  func unlessRefused<Answer>(_ ask: () async throws -> Answer?) async throws -> Answer? {
    do { return try await ask() } catch is ServerError { return nil }
  }

  /// `path` has to be encoded already.
  func address(_ path: String, _ parameters: Parameters = []) -> URL {
    var text = base.absoluteString + path
    if !parameters.isEmpty { text += "?" + encoded(parameters) }
    // What is added to the address of the server is always encoded, so it is still an address.
    return URL(string: text) ?? base
  }

  private func encoded(_ parameters: Parameters) -> String {
    parameters.map { "\($0.0.encoded)=\($0.1.encoded)" }.joined(separator: "&")
  }

  func execute(_ request: URLRequest, wait: TimeInterval = usualWait) async throws -> Data {
    try await checked {
      var request = request
      request.timeoutInterval = wait
      return try await session.data(for: request)
    } again: {
      request.httpMethod == "GET"
    }
  }

  func checked<Body>(
    _ load: () async throws -> (Body, URLResponse), again: () -> Bool
  ) async throws -> Body {
    do {
      let (body, response) = try await load()
      let status = (response as? HTTPURLResponse)?.statusCode ?? 0
      guard (200...299).contains(status) else {
        throw ServerError(code: -status, message: "The server answered \(status)")
      }
      return body
    } catch let error as URLError {
      // Nobody is waiting for that answer any more.
      if error.code == .cancelled { throw CancellationError() }
      // A phone changes networks often and leaves dead connections behind; a new one usually works.
      if error.code == .networkConnectionLost, again() {
        return try await checked(load, again: { false })
      }
      // The original also has the whole address, with the token in it.
      throw URLError(
        error.code, userInfo: [NSLocalizedDescriptionKey: error.localizedDescription])
    }
  }
}

extension String {
  private static let unreserved = CharacterSet(
    charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~")

  /// Also "+", which servers read as a space and `URLComponents` leaves as it is.
  var encoded: String { addingPercentEncoding(withAllowedCharacters: Self.unreserved) ?? "" }
}
