import Foundation

/// The year in music, from January to the end of November. What there was too little of is nil and is not shown.
public struct Recap: Hashable, Sendable {
  public let year: Int
  public let minutes: Int
  /// Minutes of each day since 1 January.
  public let days: [Double]
  public let biggest: LocalDate
  public let artist: TopArtist
  public let artists: [String]
  public let songs: [Counted]
  public let streak: Streak?
  /// Minutes at each hour of the day.
  public let hours: [Double]
  public let craze: Craze?
  /// What was played most each month, from January to November.
  public let months: [Song?]
  /// The songs of the year that are in the library.
  public let playlist: [Song]

  /// A song that is no longer in the library is marked as gone.
  public struct Counted: Hashable, Sendable {
    public let song: Song
    public let plays: Int
  }

  public struct TopArtist: Hashable, Sendable {
    public let name: String
    public let picture: String?
    public let plays: Int
    public let songs: Int
    public let days: Int
    public let best: Song
  }

  public struct Streak: Hashable, Sendable {
    public let from: LocalDate
    public let to: LocalDate
    public var days: Int { to.sinceEpoch - from.sinceEpoch + 1 }
  }

  public struct Craze: Hashable, Sendable {
    public let song: Song
    public let on: LocalDate
    public let times: Int
  }

  private static let minute = 60_000
  private static let top = 5
  private static let playlistSize = 50
  private static let fewestPlays = 50
  private static let fewestInADay = 4
  private static let fewestDays = 4

  /// The year whose summary can be seen on `day`: only in the first two weeks of December.
  public static func year(on day: LocalDate) -> Int? {
    day.month == 12 && day.day <= 14 ? day.year : nil
  }

  public static func first(_ year: Int) -> LocalDate { LocalDate(year, 1, 1) }
  public static func last(_ year: Int) -> LocalDate { LocalDate(year, 11, 30) }

  /// Nil when there is too little to tell. Songs go by title and artist, as their ids change over a year, and
  /// `catalog` says what they are called now.
  public init?(_ year: Int, plays: [PlayRecord], catalog: Catalog, timeZone: TimeZone) {
    let names = Names(catalog)
    let all = Self.heard(year, plays, timeZone)
    let done = all.filter(\.play.done)
    let bySong = done.grouped(by: \.song).map(\.items)
    if done.count < Self.fewestPlays || bySong.count < Self.top { return nil }
    let ranking = Self.ranked(bySong)
    let songs = ranking.prefix(Self.top).map { Counted(song: names.song($0), plays: $0.count) }

    let artistOf = names.artists(of: done)
    func artist(_ one: One) -> String { artistOf[one.play.artist] ?? "" }
    func plain(_ name: String) -> String {
      let key = key(name)
      return key.isEmpty ? name : key
    }
    let stars = Self.ranked(
      done.filter { !artist($0).isEmpty }.grouped { plain(artist($0)) }.map(\.items))
    guard let star = stars.first else { return nil }
    func name(_ some: [One]) -> String {
      let name = artist(some[some.count - 1])
      return names.artists[plain(name)]?.name ?? name
    }
    let theirs = Self.ranked(star.grouped(by: \.song).map(\.items)).map(names.song)

    self.year = year
    self.songs = songs
    self.artist = TopArtist(
      name: name(star), picture: names.pictures[plain(artist(star[star.count - 1]))],
      plays: star.count, songs: theirs.count, days: Set(star.map(\.day)).count,
      // The song of the year has its own page.
      best: theirs.first { $0.id != songs[0].song.id } ?? theirs[0])
    artists = stars.prefix(Self.top).map(name)

    let start = Self.first(year)
    var perDay = [Int](
      repeating: 0, count: Self.last(year).sinceEpoch - start.sinceEpoch + 1)
    var perHour = [Int](repeating: 0, count: 24)
    for one in all {
      perDay[one.day - start.sinceEpoch] += one.play.listened
      perHour[one.hour] += one.play.listened
    }
    minutes = perDay.reduce(0, +) / Self.minute
    days = perDay.map { Double($0) / Double(Self.minute) }
    hours = perHour.map { Double($0) / Double(Self.minute) }
    biggest = start.adding(days: perDay.indices.max { perDay[$0] < perDay[$1] } ?? 0)
    streak = Self.longest(perDay, since: start)

    let days = done.grouped { SongDay(song: $0.song, day: $0.day) }.map(\.items)
    craze = Self.ranked(days).first.flatMap { some in
      some.count < Self.fewestInADay
        ? nil
        : Craze(song: names.song(some), on: LocalDate(sinceEpoch: some[0].day), times: some.count)
    }
    let byMonth = Dictionary(grouping: done) { LocalDate(sinceEpoch: $0.day).month }
    months = (1...11).map { month in
      byMonth[month].map { names.song(Self.ranked($0.grouped(by: \.song).map(\.items))[0]) }
    }
    playlist = Array(
      ranking.map(names.song).filter { !$0.isGone }.unique(by: \.id).prefix(Self.playlistSize))
  }

  private struct SongDay: Hashable {
    let song: String
    let day: Int
  }

  private struct One {
    let play: PlayRecord
    let song: String
    /// Since 1970.
    let day: Int
    let hour: Int
  }

  private struct Written: Hashable {
    let title: String
    let artist: String?
  }

  private static func heard(_ year: Int, _ plays: [PlayRecord], _ timeZone: TimeZone) -> [One] {
    let from = Int(first(year).start(in: timeZone).timeIntervalSince1970) * 1000
    let until = Int(last(year).adding(days: 1).start(in: timeZone).timeIntervalSince1970) * 1000
    var keys: [Written: String] = [:]
    return plays.filter { (from..<until).contains($0.started) && !$0.title.isBlank }
      .sorted { $0.started < $1.started }
      .map { play in
        let written = Written(title: play.title, artist: play.artist)
        let key =
          keys[written] ?? Song(id: play.song, title: play.title, artist: play.artist).sameKey
        keys[written] = key
        let at = Date(timeIntervalSince1970: Double(play.started) / 1000)
        let (day, hour) = LocalDate.parts(at, in: timeZone)
        return One(play: play, song: key, day: day, hour: hour)
      }
  }

  /// The most played first, and between those, the ones heard for longer.
  private static func ranked(_ groups: [[One]]) -> [[One]] {
    groups.map { (items: $0, time: $0.reduce(0) { $0 + $1.play.listened }) }
      .sorted { ($0.items.count, $0.time) > ($1.items.count, $1.time) }.map(\.items)
  }

  private static func longest(_ perDay: [Int], since start: LocalDate) -> Streak? {
    var run = 0
    var longest = 0
    var end = 0
    for (i, listened) in perDay.enumerated() {
      run = listened >= minute ? run + 1 : 0
      if run > longest { (longest, end) = (run, i) }
    }
    if longest < fewestDays { return nil }
    return Streak(from: start.adding(days: end - longest + 1), to: start.adding(days: end))
  }

  /// What everything is called now.
  private struct Names {
    let artists: [String: Artist]
    let pictures: [String: String]
    private let byId: [String: Song]
    private let byKey: [String: Song]

    init(_ catalog: Catalog) {
      artists = Dictionary(catalog.artists.map { (key($0.name), $0) }) { $1 }
      pictures = Taste.pictures(catalog.artists)
      byId = Dictionary(catalog.songs.map { ($0.id, $0) }) { $1 }
      byKey = Dictionary(catalog.songs.map { ($0.sameKey, $0) }) { first, _ in first }
    }

    func song(_ some: [One]) -> Song {
      let last = some[some.count - 1]
      let play = last.play
      if let song = byId[play.song], song.sameKey == last.song { return song }
      return byKey[last.song]
        ?? Song(
          id: play.song, title: play.title, artist: play.artist, album: play.album,
          albumId: play.albumId, artistId: play.artistId,
          coverArt: some.last { $0.play.cover != nil }?.play.cover, duration: play.length / 1000,
          isGone: true)
    }

    /// The first one of a song with several, unless together they are someone's name.
    func artists(of plays: [One]) -> [String?: String] {
      plays.reduce(into: [:]) { called, one in
        guard called[one.play.artist] == nil else { return }
        let whole = one.play.artist ?? ""
        called[one.play.artist] =
          artists[key(whole)] != nil ? whole : Song(id: "", artist: whole).everyone.first ?? ""
      }
    }
  }
}
