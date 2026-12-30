/// What was played most in some time.
public struct Stats: Hashable, Sendable {
  public let minutes: Int
  /// Nothing was heard, not even for a moment.
  public let isEmpty: Bool
  /// Only the songs heard for long enough.
  public let plays: Int
  public let songs: [Ranked]
  public let artists: [Ranked]
  public let albums: [Ranked]

  public struct Ranked: Hashable, Identifiable, Sendable {
    public let id: String
    public let title: String
    public let subtitle: String?
    public let cover: String?
    public let plays: Int
    public let minutes: Int
  }

  /// `albumOf` says the album that a part belongs to, as the server may have split it.
  public init(_ plays: [PlayRecord], albumOf: (String) -> String = { $0 }) {
    minutes = Self.minutes(plays)
    isEmpty = plays.isEmpty
    self.plays = plays.count(where: \.done)
    songs = Self.top(plays, id: \.song, title: \.title, subtitle: \.artist)
    artists = Self.top(plays, id: \.artistId, title: { $0.artist ?? "" }, subtitle: { _ in nil })
    albums = Self.top(
      plays, id: { $0.albumId.map(albumOf) }, title: { $0.album ?? "" }, subtitle: \.artist)
  }

  private static func top(
    _ plays: [PlayRecord], id: (PlayRecord) -> String?, title: (PlayRecord) -> String,
    subtitle: (PlayRecord) -> String?
  ) -> [Ranked] {
    var groups: [String: [PlayRecord]] = [:]
    for play in plays { if let id = id(play) { groups[id, default: []].append(play) } }
    let ranked = groups.map { id, plays in
      let last = plays.max { $0.started < $1.started }
      return (
        Ranked(
          id: id, title: last.map(title) ?? "", subtitle: last.flatMap(subtitle),
          cover: last?.cover, plays: plays.count(where: \.done), minutes: minutes(plays)),
        time: time(plays)
      )
    }
    // The id, because a dictionary has another order every time.
    return Array(
      ranked.filter { $0.0.plays > 0 }
        .sorted { ($0.0.plays, $0.time, $1.0.id) > ($1.0.plays, $1.time, $0.0.id) }
        .map(\.0).prefix(most))
  }

  private static func time(_ plays: [PlayRecord]) -> Int { plays.reduce(0) { $0 + $1.listened } }
  private static func minutes(_ plays: [PlayRecord]) -> Int { time(plays) / 60_000 }
  private static let most = 10
}
