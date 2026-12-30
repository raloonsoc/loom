/// Why a song started. It is kept by its position.
public enum Came: Int, Codable, Sendable { case next, chosen, back }

/// Why it stopped. `unknown` is for what was heard before this was written down. It is kept by its position.
public enum Left: Int, Codable, Sendable { case unknown, finished, skipped, changed }

/// One time a song was heard. Times are in milliseconds.
public struct Heard: Hashable, Sendable {
  public var song: String
  public var title: String
  public var artist: String?
  public var startedAt: Int
  public var listened: Int
  public var length: Int
  public var came: Came
  public var left: Left
  /// Started again from the beginning without leaving it.
  public var again: Int

  public init(
    song: String, title: String, artist: String?, startedAt: Int, listened: Int, length: Int,
    came: Came = .next, left: Left = .unknown, again: Int = 0
  ) {
    self.song = song
    self.title = title
    self.artist = artist
    self.startedAt = startedAt
    self.listened = listened
    self.length = length
    self.came = came
    self.left = left
    self.again = again
  }
}

extension Heard {
  public init(_ play: PlayRecord) {
    self.init(
      song: play.song, title: play.title, artist: play.artist, startedAt: play.started,
      listened: play.listened, length: play.length, came: Came(rawValue: play.came) ?? .next,
      left: Left(rawValue: play.ended) ?? .unknown, again: play.again)
  }
}

/// One time a song was heard, as it is kept on the server. Times are in milliseconds, and `came` and `ended` are the
/// positions of `Came` and `Left`.
public struct PlayRecord: Hashable, Sendable {
  public var song: String
  public var title: String
  public var artist: String?
  public var artistId: String?
  public var album: String?
  public var albumId: String?
  public var cover: String?
  public var started: Int
  public var listened: Int
  public var done: Bool
  public var length: Int
  public var came: Int
  public var ended: Int
  public var again: Int

  public init(
    song: String, title: String = "", artist: String? = nil, artistId: String? = nil,
    album: String? = nil, albumId: String? = nil, cover: String? = nil, started: Int = 0,
    listened: Int = 0, done: Bool = false, length: Int = 0, came: Int = 0, ended: Int = 0,
    again: Int = 0
  ) {
    self.song = song
    self.title = title
    self.artist = artist
    self.artistId = artistId
    self.album = album
    self.albumId = albumId
    self.cover = cover
    self.started = started
    self.listened = listened
    self.done = done
    self.length = length
    self.came = came
    self.ended = ended
    self.again = again
  }
}

extension Song {
  /// As it was when it was heard.
  public init(_ play: PlayRecord) {
    self.init(
      id: play.song, title: play.title, artist: play.artist, album: play.album,
      albumId: play.albumId, artistId: play.artistId, coverArt: play.cover,
      duration: play.length / 1000)
  }
}

extension PlayRecord: Codable {
  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    song = try from.id(.song)
    title = try from.text(.title) ?? ""
    artist = try from.text(.artist)
    artistId = try from.text(.artistId)
    album = try from.text(.album)
    albumId = try from.text(.albumId)
    cover = try from.text(.cover)
    started = try from.number(.started) ?? 0
    listened = try from.number(.listened) ?? 0
    done = try from.flag(.done)
    length = try from.number(.length) ?? 0
    came = try from.number(.came) ?? 0
    ended = try from.number(.ended) ?? 0
    again = try from.number(.again) ?? 0
  }
}

/// `next` is where to go on from.
public struct PlayPage: Hashable, Sendable {
  public var ok = false
  public var plays: [PlayRecord] = []
  public var added = 0
  public var next = 0
}

extension PlayPage: Codable {
  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    ok = try from.flag(.ok)
    plays = try from.list(.plays)
    added = try from.number(.added) ?? 0
    next = try from.number(.next) ?? 0
  }
}
