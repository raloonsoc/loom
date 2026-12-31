import Foundation

extension Playlist {
  /// Its cover or, if the server has none for it, those of the first four albums in it. With fewer
  /// than four, the first one.
  public func pictures(_ songs: [Song]) -> [String] {
    if let coverArt { return [coverArt] }
    var albums: Set<String> = []
    let found = songs.filter { $0.coverArt != nil && albums.insert($0.albumId ?? $0.id).inserted }
      .prefix(4).compactMap(\.coverArt)
    return found.count == 4 ? found : Array(found.prefix(1))
  }
}

public enum PlaylistSort: String, Codable, Sendable { case name, recent, custom }

/// How the playlists are listed. Subsonic has no such thing, so each phone keeps its own.
public struct PlaylistOrder: Hashable, Codable, Sendable {
  public var sort = PlaylistSort.name
  public var custom: [String] = []

  public init(sort: PlaylistSort = .name, custom: [String] = []) {
    self.sort = sort
    self.custom = custom
  }

  public func arrange(_ lists: [Playlist]) -> [Playlist] {
    switch sort {
    case .name: lists.sorted { $0.name.localizedCompare($1.name) == .orderedAscending }
    // Dates come as ISO 8601 in UTC, which sorts as text.
    case .recent: lists.sorted { $0.changed ?? "" > $1.changed ?? "" }
    // Playlists made after arranging them have no place yet and go first, where they are seen.
    case .custom:
      lists.map { ($0, custom.firstIndex(of: $0.id) ?? -1) }.sorted { $0.1 < $1.1 }.map(\.0)
    }
  }
}
