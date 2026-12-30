import Foundation

public struct Song: Hashable, Identifiable, Sendable {
  public var id: String
  public var title = ""
  public var artist: String?
  public var album: String?
  public var albumId: String?
  public var artistId: String?
  public var coverArt: String?
  /// In seconds.
  public var duration = 0
  public var track: Int?
  public var discNumber: Int?
  public var suffix: String?
  public var contentType: String?
  public var size: Int?
  /// In kbps.
  public var bitRate: Int?
  public var bitDepth: Int?
  /// In hertz.
  public var samplingRate: Int?
  public var starred: String?
  public var replayGain: ReplayGain?
  /// Everyone in the song. Some servers only give the first one as `artist`.
  public var displayArtist: String?
  /// No longer in the library: it can be shown, but not played.
  public var isGone = false
  /// Where a radio station is heard. It is live: it has no length, and the server knows nothing about it.
  public var stream: String?
  public var isEpisode = false

  public var isLive: Bool { stream != nil }
  public var isMusic: Bool { !isLive && !isEpisode }
  public var albumPage: String? { albumId.flatMap { isInLibrary($0) ? $0 : nil } }
  public var artistPage: String? { artistId.flatMap { isInLibrary($0) ? $0 : nil } }
  /// Nil if the server does not say enough to know.
  public var kbps: Int? {
    guard let size, size > 0, duration > 0 else { return nil }
    return size * 8 / duration / 1000
  }
  public var number: Int? { track.flatMap { $0 > 0 ? $0 : nil } }
  public var disc: Int { max(discNumber ?? 1, 1) }
  public var subtitle: String {
    if isLive { return "Live" }
    if let displayArtist, !displayArtist.isBlank { return displayArtist }
    return artist ?? (isEpisode ? album : nil) ?? ""
  }
}

extension Song: Codable {
  enum CodingKeys: String, CodingKey {
    case id, title, artist, album, albumId, artistId, coverArt, duration, track, discNumber, suffix
    case contentType, size, bitRate, bitDepth, samplingRate, starred, replayGain, displayArtist
    case stream
    case isGone = "gone"
    case isEpisode = "episode"
  }

  public init(from decoder: any Decoder) throws {
    let from = try decoder.container(keyedBy: CodingKeys.self)
    id = try from.id(.id)
    title = try from.text(.title) ?? ""
    artist = try from.text(.artist)
    album = try from.text(.album)
    albumId = try from.text(.albumId)
    artistId = try from.text(.artistId)
    coverArt = try from.text(.coverArt)
    duration = try from.number(.duration) ?? 0
    track = try from.number(.track)
    discNumber = try from.number(.discNumber)
    suffix = try from.text(.suffix)
    contentType = try from.text(.contentType)
    size = try from.number(.size)
    bitRate = try from.number(.bitRate)
    bitDepth = try from.number(.bitDepth)
    samplingRate = try from.number(.samplingRate)
    starred = try from.text(.starred)
    replayGain = try from.decodeIfPresent(ReplayGain.self, forKey: .replayGain)
    displayArtist = try from.text(.displayArtist)
    isGone = try from.flag(.isGone)
    stream = try from.text(.stream)
    isEpisode = try from.flag(.isEpisode)
  }
}

public struct ReplayGain: Hashable, Codable, Sendable {
  public var trackGain: Double?
  public var trackPeak: Double?
}

/// How some servers call the music they offer without having it.
private let elsewhere = ["yt:", "ytalb:", "ytart:"]

/// Only what the server already has is shown or played, whatever else it offers.
public func isInLibrary(_ id: String) -> Bool { !elsewhere.contains { id.hasPrefix($0) } }

extension Array where Element: Identifiable, Element.ID == String {
  public var inLibrary: Self { filter { isInLibrary($0.id) } }
}

extension String {
  var isBlank: Bool { allSatisfy(\.isWhitespace) }
  var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}
