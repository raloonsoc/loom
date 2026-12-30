import CryptoKit
import Foundation

/// The lists of albums a server makes, by the name it knows them by.
public enum AlbumList: String, CaseIterable, Codable, CodingKeyRepresentable, Sendable {
  case recent
  case added = "newest"
  case mostPlayed = "frequent"
  case rated = "highest"
  case random
  case starred
  case name = "alphabeticalByName"
  case artist = "alphabeticalByArtist"

  /// The ones Listen now does not show.
  static let onlyInLibrary: Set = [name, artist]
}

/// Where a page of albums comes from.
public enum AlbumSource: Hashable, Sendable {
  case sorted(AlbumList)
  case genre(String)
  /// By its first year.
  case decade(Int)

  /// How to ask the server for it.
  var parameters: [(String, String)] {
    switch self {
    case .sorted(let list): [("type", list.rawValue)]
    case .genre(let name): [("type", "byGenre"), ("genre", name)]
    case .decade(let first):
      [("type", "byYear"), ("fromYear", String(first)), ("toYear", String(first + 9))]
    }
  }

  /// What to call it in a file, where a genre can have any letter.
  public var key: String { "albums-" + md5("\(parameters)") }
}

func md5(_ text: String) -> String {
  Insecure.MD5.hash(data: Data(text.utf8)).map { String(format: "%02x", $0) }.joined()
}

/// `next` is where the following page starts, if there is one.
public struct AlbumPage: Sendable {
  public let albums: [Album]
  public let next: Int?

  public init(albums: [Album], next: Int?) {
    self.albums = albums
    self.next = next
  }
}

/// What Library offers, in the order of the desktop's sidebar.
public enum LibrarySection: String, CaseIterable, Codable, Sendable {
  case albums, artists, genres, years, favorites, folders, radio, podcasts, downloads

  /// What not every server has.
  public static let optional: Set = [folders, radio, podcasts]

  public static func offered(_ found: Set<LibrarySection>) -> [LibrarySection] {
    allCases.filter { !optional.contains($0) || found.contains($0) }
  }
}

/// Which of the `count` colors a name has: always the same one, also in the other apps.
public func colorIndex(of name: String, among count: Int) -> Int {
  let hash = name.utf8.reduce(UInt64(0)) { $0 &* 31 &+ UInt64($1) }
  return Int(hash % UInt64(count))
}
