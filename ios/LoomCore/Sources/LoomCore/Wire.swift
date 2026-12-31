import Foundation

/// An answer of the server, with what it says under one key.
struct Reply<Answer: Decodable>: DecodableWithConfiguration {
  let answer: Answer?

  private struct Problem: Decodable {
    let code: Int?
    let message: String?
  }

  init(from decoder: any Decoder, configuration key: String) throws {
    let outer = try decoder.container(keyedBy: Key.self)
    let response = try outer.nestedContainer(keyedBy: Key.self, forKey: "subsonic-response")
    guard try response.text("status") == "ok" else {
      let problem = try? response.decode(Problem.self, forKey: "error")
      throw ServerError(
        code: problem?.code ?? 0, message: problem?.message ?? "The server rejected the request")
    }
    let key = Key(stringLiteral: key)
    guard
      (try? response.nestedContainer(keyedBy: Key.self, forKey: key)) != nil
        || (try? response.nestedUnkeyedContainer(forKey: key)) != nil
    else {
      answer = nil
      return
    }
    do { answer = try response.decode(Answer.self, forKey: key) } catch is DecodingError {
      throw ServerError(code: 0, message: "The server sent an unexpected answer")
    }
  }

  private struct Key: CodingKey, ExpressibleByStringLiteral {
    let stringValue: String
    var intValue: Int? { nil }

    init(stringLiteral value: String) { stringValue = value }
    init(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
  }
}

/// What the server sends, before turning it into what the app uses.
enum Wire {
  /// Something the server can do.
  struct Extension: Decodable {
    let name: String
  }

  struct Nothing: Decodable {}
  struct Playlists: Decodable { let playlist: [Playlist]? }
  struct Albums: Decodable { let album: [Album]? }
  struct Genres: Decodable { let genre: [Genre]? }
  struct Artists: Decodable { let index: [Index<Artist>]? }
  struct Index<Item: Decodable>: Decodable {
    let name: String?
    let artist: [Item]?
  }
  struct TopSongs: Decodable { let song: [Song]? }
  struct SimilarSongs: Decodable { let song: [Song]? }

  struct ArtistInfo: Decodable {
    let biography: String?
    let similarArtist: [Known]?

    /// Some servers also name artists they do not have, without an id or with an empty one.
    struct Known: Decodable {
      let artist: Artist?

      init(from decoder: any Decoder) throws {
        let artist = try? Artist(from: decoder)
        self.artist = artist?.id.isEmpty ?? true ? nil : artist
      }
    }
  }

  struct Indexes: Decodable {
    let index: [Index<Folder>]?
    let child: [Child]?
  }

  struct Directory: Decodable { let child: [Child]? }

  /// A folder or a file.
  struct Child: Decodable {
    let song: Song
    let isFolder: Bool
    let isVideo: Bool

    private enum CodingKeys: String, CodingKey {
      case isVideo
      case isFolder = "isDir"
    }

    init(from decoder: any Decoder) throws {
      song = try Song(from: decoder)
      let from = try decoder.container(keyedBy: CodingKeys.self)
      isFolder = try from.flag(.isFolder)
      isVideo = try from.flag(.isVideo)
    }
  }

  static func contents(_ children: [Child]?) -> FolderContents {
    let children = children ?? []
    return FolderContents(
      folders: children.filter(\.isFolder).map { Folder(id: $0.song.id, name: $0.song.title) },
      songs: children.filter { !$0.isFolder && !$0.isVideo }.map(\.song).inLibrary)
  }

  struct Radio: Decodable { let internetRadioStation: [Station]? }

  struct Station: Decodable {
    /// Nil when it cannot be played.
    let song: Song?

    private enum CodingKeys: String, CodingKey { case id, name, streamUrl }

    init(from decoder: any Decoder) throws {
      let from = try decoder.container(keyedBy: CodingKeys.self)
      let stream = try from.text(.streamUrl)?.trimmed ?? ""
      guard let url = URL(string: stream), let scheme = url.scheme?.lowercased(),
        ["http", "https"].contains(scheme), url.host() != nil
      else {
        song = nil
        return
      }
      // A song could have the same id.
      song = Song(
        id: "station:\(try from.id(.id))", title: try from.text(.name) ?? "", stream: stream)
    }
  }

  struct Podcasts: Decodable { let channel: [Channel]? }

  struct Channel: Decodable {
    let id: String
    let show: Show
    let episode: [Item]

    private enum CodingKeys: String, CodingKey {
      case id, title, url, description, coverArt, episode
    }

    init(from decoder: any Decoder) throws {
      let from = try decoder.container(keyedBy: CodingKeys.self)
      id = try from.text(.id) ?? ""
      show = Show(
        id: id, title: try from.text(.title) ?? from.text(.url) ?? id,
        description: try from.text(.description), coverArt: try from.text(.coverArt))
      episode = try from.list(.episode)
    }
  }

  /// An episode has its own id, and another one for its audio.
  struct Item: Decodable {
    private let content: Episode

    private enum CodingKeys: String, CodingKey {
      case id, streamId, title, publishDate, status, duration, coverArt, album, artist, channelId
    }

    init(from decoder: any Decoder) throws {
      let from = try decoder.container(keyedBy: CodingKeys.self)
      let title = try from.text(.title) ?? ""
      let duration = try from.number(.duration) ?? 0
      var song: Song?
      if let audio = try from.text(.streamId), try from.text(.status) == "completed" {
        song = Song(
          id: audio, title: title, artist: try from.text(.artist), album: try from.text(.album),
          coverArt: try from.text(.coverArt), duration: duration, isEpisode: true)
      }
      content = Episode(
        id: try from.id(.id), title: title, published: try from.text(.publishDate),
        duration: duration, song: song, show: try from.text(.channelId))
    }

    func episode(of show: String?) -> Episode {
      var episode = content
      episode.show = content.show ?? show
      return episode
    }
  }

  struct PlainLyrics: Decodable { let value: String? }
  struct LyricsList: Decodable { let structuredLyrics: [Structured]? }

  struct Structured: Decodable {
    let kind: String?
    private let synced: Bool?
    private let offset: Int?
    private let line: [Line]?
    private let cueLine: [CueLine]?

    var isSynced: Bool { synced ?? false }

    var lyrics: Lyrics {
      let offset = offset ?? 0
      let lines = (line ?? []).enumerated().map { i, line in
        let text = line.value ?? ""
        let cues = cueLine?.first { $0.index == i }
        return LyricLine(
          text: text.trimmed, start: isSynced ? (line.start ?? 0) - offset : nil,
          words: cues?.words(of: text, offset: offset) ?? [])
      }
      if !isSynced { return Lyrics(lines: lines) }
      return Lyrics(lines: lines.sorted { $0.start ?? 0 < $1.start ?? 0 }, isSynced: true)
    }
  }

  struct Line: Decodable {
    let value: String?
    let start: Int?
  }

  struct Cue: Decodable {
    let start: Int?
    let end: Int?
    let byteStart: Int?
    let byteEnd: Int?
  }

  struct CueLine: Decodable {
    let index: Int?
    let value: String?
    let cue: [Cue]?

    /// The times of each word, or nothing when they do not belong to `line` or go backwards.
    func words(of line: String, offset: Int) -> [LyricWord] {
      let value = value ?? ""
      if value.trimmed != line.trimmed { return [] }
      let margin = value.prefix(while: \.isWhitespace).count
      var words: [LyricWord] = []
      for cue in cue ?? [] {
        guard
          var word = Lyrics.word(
            in: value, first: cue.byteStart ?? -1, last: cue.byteEnd ?? -1,
            start: (cue.start ?? 0) - offset, end: cue.end.map { $0 - offset })
        else { return [] }
        word.from -= margin
        word.to -= margin
        if let last = words.last, last.start > word.start || last.to > word.from { return [] }
        words.append(word)
      }
      let length = value.trimmed.count
      return words.allSatisfy { $0.from >= 0 && $0.to <= length } ? words : []
    }
  }
}
