import Foundation

/// Servers often only know the year.
public struct ItemDate: Hashable, Codable, Sendable {
  public var year: Int?
  public var month: Int?
  public var day: Int?
}

public struct Album: Hashable, Identifiable, Sendable {
  public var id: String
  public var name = ""
  public var artist: String?
  public var artistId: String?
  public var coverArt: String?
  public var songCount = 0
  public var duration = 0
  public var year: Int?
  public var starred: String?
  public var releaseTypes: [String] = []
  public var played: String?
  public var userRating = 0
  public var originalReleaseDate: ItemDate?
  public var songs: [Song] = []
  /// The ids of the albums of the server that make this one, if they are several: see `joined`.
  public var parts: [String] = []

  /// What is known of the album of a song, enough to open it.
  public static func named(_ name: String, id: String) -> Album { Album(id: id, name: name) }

  public var ids: [String] { parts.isEmpty ? [id] : parts }
  public var isShort: Bool { releaseTypes.contains { ["single", "ep"].contains($0.lowercased()) } }
  public var playedAt: Date? { date(played) }

  var onlyLibrary: Album {
    var album = self
    album.songs = songs.inLibrary
    return album
  }
}

extension Album: Codable {
  enum CodingKeys: String, CodingKey {
    case id, name, artist, artistId, coverArt, songCount, duration, year, starred, releaseTypes
    case played, userRating, originalReleaseDate, parts
    case songs = "song"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    id = try from.id(.id)
    name = try from.text(.name) ?? ""
    artist = try from.text(.artist)
    artistId = try from.text(.artistId)
    coverArt = try from.text(.coverArt)
    songCount = try from.number(.songCount) ?? 0
    duration = try from.number(.duration) ?? 0
    year = try from.number(.year)
    starred = try from.text(.starred)
    releaseTypes = try from.list(.releaseTypes)
    played = try from.text(.played)
    userRating = try from.number(.userRating) ?? 0
    originalReleaseDate = try from.decodeIfPresent(ItemDate.self, forKey: .originalReleaseDate)
    songs = try from.list(.songs)
    parts = try from.list(.parts)
  }
}

public struct Artist: Hashable, Identifiable, Sendable {
  public var id: String
  public var name = ""
  public var coverArt: String?
  public var albumCount = 0
  public var starred: String?
  public var albums: [Album] = []

  /// What is known of the artist of a song, enough to open it.
  public static func named(_ name: String, id: String) -> Artist { Artist(id: id, name: name) }

  var onlyLibrary: Artist {
    var artist = self
    artist.albums = albums.inLibrary
    return artist
  }
}

extension Artist: Codable {
  enum CodingKeys: String, CodingKey {
    case id, name, coverArt, albumCount, starred
    case albums = "album"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    id = try from.id(.id)
    name = try from.text(.name) ?? ""
    coverArt = try from.text(.coverArt)
    albumCount = try from.number(.albumCount) ?? 0
    starred = try from.text(.starred)
    albums = try from.list(.albums)
  }
}

public struct ArtistGroup: Hashable, Codable, Sendable {
  public var name: String
  public var artists: [Artist]
}

public struct Genre: Hashable, Sendable {
  public var name = ""
  public var albumCount = 0
  public var songCount = 0
}

extension Genre: Codable {
  enum CodingKeys: String, CodingKey {
    case albumCount, songCount
    case name = "value"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    name = try from.text(.name) ?? ""
    albumCount = try from.number(.albumCount) ?? 0
    songCount = try from.number(.songCount) ?? 0
  }
}

public struct Folder: Hashable, Identifiable, Sendable {
  public var id: String
  public var name = ""
}

extension Folder: Codable {
  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    id = try from.id(.id)
    name = try from.text(.name) ?? ""
  }
}

public struct FolderContents: Hashable, Codable, Sendable {
  public var folders: [Folder] = []
  public var songs: [Song] = []

  public var isEmpty: Bool { folders.isEmpty && songs.isEmpty }
}

/// A podcast.
public struct Show: Hashable, Codable, Identifiable, Sendable {
  public var id: String
  public var title = ""
  public var description: String?
  public var coverArt: String?
}

public struct Episode: Hashable, Codable, Identifiable, Sendable {
  public var id: String
  public var title = ""
  public var published: String?
  public var duration = 0
  /// Missing until the server has downloaded it.
  public var song: Song?
  public var show: String?

  /// With the name and the cover of its show, if it is one of `shows`.
  public func from(_ shows: [Show]) -> Episode {
    guard let from = shows.first(where: { $0.id == show }) else { return self }
    var episode = self
    episode.song?.album = song?.album ?? from.title
    episode.song?.coverArt = song?.coverArt ?? from.coverArt
    return episode
  }
}

extension Playlist {
  /// What is known of a downloaded one, enough to open it.
  public static func named(_ name: String, id: String) -> Playlist { Playlist(id: id, name: name) }
}

public struct Playlist: Hashable, Identifiable, Sendable {
  public var id: String
  public var name = ""
  public var owner: String?
  public var coverArt: String?
  public var songCount = 0
  public var duration = 0
  public var changed: String?
  public var isReadOnly = false
  public var songs: [Song] = []
}

extension Playlist: Codable {
  enum CodingKeys: String, CodingKey {
    case id, name, owner, coverArt, songCount, duration, changed
    case isReadOnly = "readonly"
    case songs = "entry"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    id = try from.id(.id)
    name = try from.text(.name) ?? ""
    owner = try from.text(.owner)
    coverArt = try from.text(.coverArt)
    songCount = try from.number(.songCount) ?? 0
    duration = try from.number(.duration) ?? 0
    changed = try from.text(.changed)
    isReadOnly = try from.flag(.isReadOnly)
    songs = try from.list(.songs)
  }
}

public struct SearchResult: Hashable, Sendable {
  public var artists: [Artist] = []
  public var albums: [Album] = []
  public var songs: [Song] = []

  public var isEmpty: Bool { artists.isEmpty && albums.isEmpty && songs.isEmpty }

  var onlyLibrary: SearchResult {
    SearchResult(artists: artists.inLibrary, albums: albums.inLibrary, songs: songs.inLibrary)
  }
}

extension SearchResult: Codable {
  enum CodingKeys: String, CodingKey {
    case artists = "artist"
    case albums = "album"
    case songs = "song"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    artists = try from.list(.artists)
    albums = try from.list(.albums)
    songs = try from.list(.songs)
  }
}

/// The queue as the server keeps it, to go on in another app.
public struct ServerQueue: Hashable, Sendable {
  public var current: String?
  /// In milliseconds.
  public var position = 0
  public var changed: String?
  public var changedBy: String?
  public var songs: [Song] = []

  public var currentIndex: Int { songs.firstIndex { $0.id == current } ?? 0 }
  public var isFromAnotherApp: Bool {
    changedBy.map { $0.lowercased() != SubsonicClient.name } ?? false
  }

  var onlyLibrary: ServerQueue {
    var queue = self
    queue.songs = songs.inLibrary
    if !queue.songs.contains(where: { $0.id == current }) { queue.position = 0 }
    return queue
  }
}

extension ServerQueue: Decodable {
  enum CodingKeys: String, CodingKey {
    case current, position, changed, changedBy
    case songs = "entry"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    current = try from.text(.current)
    position = try from.number(.position) ?? 0
    changed = try from.text(.changed)
    changedBy = try from.text(.changedBy)
    songs = try from.list(.songs)
  }
}

/// A time as servers write it.
public func date(_ text: String?) -> Date? {
  guard let text else { return nil }
  return (try? Date(text, strategy: .iso8601))
    ?? (try? Date(text, strategy: Date.ISO8601FormatStyle(includingFractionalSeconds: true)))
}
