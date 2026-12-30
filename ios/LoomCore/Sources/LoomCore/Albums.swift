import Foundation

private let between = Pattern(#"\s*[,;/]\s*|\s+(?:&|x|feat\.?|ft\.?)\s+"#)

private func names(_ artist: String?) -> [String] {
  between.split((artist ?? "").trimmed).map { $0.lowercased() }
}

/// What all of them start with, in whole names: "Mora & Yandel" and "Mora & SAIKO" are by "Mora".
private func commonArtist(_ artists: [String]) -> String {
  let lists = artists.map(names)
  guard let least = lists.indices.min(by: { lists[$0].count < lists[$1].count }) else { return "" }
  let shortest = artists[least].trimmed
  let shared = lists[least].indices.prefix { i in lists.allSatisfy { $0[i] == lists[least][i] } }
  if shared.isEmpty || shared.count == lists[least].count { return shortest }
  return String(shortest[..<between.ranges(in: shortest)[shared.count - 1].lowerBound])
}

extension Album {
  fileprivate var knownYear: Int? { year.flatMap { $0 > 0 ? $0 : nil } }
}

private struct Title: Hashable {
  var name: String
  var artist: String
  var isShort = false
}

extension [Album] {
  /// Some servers make a different album for each group of artists that sing in it. Those become one, with all
  /// their ids in `parts`. Two albums by exactly the same artist are left alone: the server had another reason to
  /// tell them apart.
  public var joined: [Album] {
    var groups: [[(album: Album, names: [String])]] = []
    var alike: [Title: [Int]] = [:]
    for album in self {
      let names = names(album.artist)
      guard !album.name.isBlank, let first = names.first, !first.isEmpty else {
        groups.append([(album, names)])
        continue
      }
      let title = Title(
        name: album.name.trimmed.lowercased(), artist: first, isShort: album.isShort)
      let place = alike[title]?.first { place in
        groups[place].allSatisfy { other in
          let sameYear =
            album.knownYear == nil || other.album.knownYear == nil
            || other.album.year == album.year
          return other.names != names && sameYear
        }
      }
      if let place {
        groups[place].append((album, names))
      } else {
        alike[title, default: []].append(groups.count)
        groups.append([(album, names)])
      }
    }
    return groups.map { $0.count == 1 ? $0[0].album : join($0.map(\.album)) }
  }

  /// The newest first.
  public var decades: [DecadeCount] {
    compactMap(\.knownYear).counted { $0 / 10 * 10 }
      .map { DecadeCount(first: $0.key, albums: $0.value) }.sorted { $0.first > $1.first }
  }
}

private func join(_ albums: [Album]) -> Album {
  // The same one whatever the order, so that it is always opened by the same id.
  let ranked = albums.map { (album: $0, singers: names($0.artist).count) }.sorted { a, b in
    if a.singers != b.singers { return a.singers < b.singers }
    if a.album.songCount != b.album.songCount { return a.album.songCount > b.album.songCount }
    return a.album.id < b.album.id
  }
  let main = ranked[0].album
  var whole = main
  whole.artist = commonArtist(albums.map { $0.artist ?? "" })
  whole.coverArt = main.coverArt ?? albums.firstOf(\.coverArt)
  whole.songCount = albums.reduce(0) { $0 + $1.songCount }
  whole.duration = albums.reduce(0) { $0 + $1.duration }
  whole.year = main.knownYear ?? albums.firstOf(\.knownYear)
  whole.starred = albums.firstOf(\.starred)
  whole.played = albums.map { ($0.played, $0.playedAt ?? .distantPast) }.max { $0.1 < $1.1 }?.0
  whole.userRating = albums.reduce(0) { max($0, $1.userRating) }
  whole.originalReleaseDate = main.originalReleaseDate ?? albums.firstOf(\.originalReleaseDate)
  whole.parts = main.ids + ranked.dropFirst().flatMap(\.album.ids).sorted()
  return whole
}

extension [Album] {
  fileprivate func firstOf<Value>(_ value: (Album) -> Value?) -> Value? {
    lazy.compactMap(value).first
  }
}

/// The whole album from the pages of its `parts`.
public func wholeAlbum(_ pages: [Album]) -> Album {
  if pages.count == 1 { return pages[0] }
  var album = join(pages)
  album.songs = pages.flatMap(\.songs).unique(by: \.id)
    .sorted { ($0.disc, $0.number ?? .max) < ($1.disc, $1.number ?? .max) }
  return album
}

public struct DecadeCount: Hashable, Sendable {
  public let first: Int
  public let albums: Int
}
