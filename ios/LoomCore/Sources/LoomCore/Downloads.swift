import Foundation

/// Songs someone wants to have on the phone, together.
public struct DownloadList: Hashable, Codable, Sendable {
  public enum Kind: String, Codable, Sendable { case album, playlist, songs }

  public struct Key: Hashable, Codable, Sendable {
    public let kind: Kind
    public let id: String

    public init(kind: Kind, id: String) {
      self.kind = kind
      self.id = id
    }

    /// Songs downloaded one by one.
    public static let songs = Key(kind: .songs, id: "")
  }

  public let kind: Kind
  public let id: String
  public var title: String
  public var artist: String?
  public var coverArt: String?
  public var songs: [Song]

  public init(
    kind: Kind, id: String, title: String, artist: String? = nil, coverArt: String? = nil,
    songs: [Song]
  ) {
    self.kind = kind
    self.id = id
    self.title = title
    self.artist = artist
    self.coverArt = coverArt
    self.songs = songs
  }

  public var key: Key { Key(kind: kind, id: id) }

  /// With the size of each song on the phone, by its id.
  public func progress(_ ready: [String: Int]) -> DownloadProgress {
    let ids = Set(songs.map(\.id))
    let sizes = ids.compactMap { ready[$0] }
    return DownloadProgress(done: sizes.count, total: ids.count, bytes: sizes.reduce(0, +))
  }
}

public struct DownloadProgress: Hashable, Sendable {
  public let done: Int
  public let total: Int
  public let bytes: Int

  public var isComplete: Bool { total > 0 && done == total }

  /// With one song more.
  public func adding(_ bytes: Int) -> DownloadProgress {
    DownloadProgress(done: done + 1, total: total, bytes: self.bytes + bytes)
  }
}

/// Everything someone wants to have on the phone, the last thing first.
public struct WantedDownloads: Hashable, Codable, Sendable {
  public private(set) var lists: [DownloadList] = []

  public init() {}

  /// Each song once, by its id.
  public var songs: [String: Song] {
    Dictionary(lists.flatMap(\.songs).map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
  }

  public subscript(key: DownloadList.Key) -> DownloadList? { lists.first { $0.key == key } }

  public mutating func put(_ list: DownloadList) {
    if let place = lists.firstIndex(where: { $0.key == list.key }) {
      lists[place] = list
    } else {
      lists.insert(list, at: 0)
    }
  }

  public mutating func put(_ song: Song) {
    var loose = self[.songs] ?? DownloadList(kind: .songs, id: "", title: "Songs", songs: [])
    if loose.songs.contains(where: { $0.id == song.id }) { return }
    loose.songs.insert(song, at: 0)
    put(loose)
  }

  public mutating func remove(_ key: DownloadList.Key) { lists.removeAll { $0.key == key } }

  /// One that was downloaded by itself.
  public mutating func removeSong(_ id: String) {
    guard var loose = self[.songs] else { return }
    loose.songs.removeAll { $0.id == id }
    if loose.songs.isEmpty { remove(.songs) } else { put(loose) }
  }
}

extension Song {
  /// How its file is called on the phone. The id comes from the server and may have any letters.
  public var fileName: String {
    let name = id.addingPercentEncoding(withAllowedCharacters: .fileName) ?? ""
    guard let suffix, !suffix.isEmpty,
      suffix.unicodeScalars.allSatisfy(CharacterSet.fileName.contains)
    else { return name }
    return "\(name).\(suffix.lowercased())"
  }
}

extension CharacterSet {
  fileprivate static let fileName = CharacterSet(
    charactersIn: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789")
}
