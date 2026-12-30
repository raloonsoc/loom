import Foundation

/// What the server last said for the first page. `day` is when the random albums were drawn: they last until the
/// next one.
public struct HomeLists: Hashable, Codable, Sendable {
  public private(set) var day: Int
  public private(set) var lists: [AlbumList: [Album]]

  public init(day: Int = -1, lists: [AlbumList: [Album]] = [:]) {
    self.day = day
    self.lists = lists
  }

  /// Asks for every list at once. One without an answer stays as it was, and its error comes too.
  public func refreshed(
    today: Int, all: Bool = false, ask: @escaping @Sendable (AlbumList) async throws -> [Album]
  ) async throws -> (lists: HomeLists, error: (any Error)?) {
    let wanted = AlbumList.allCases.filter { list in
      list != .name && (all || list != .random || day != today)
    }
    var answers: [AlbumList: Result<[Album], any Error>] = [:]
    await withTaskGroup { group in
      for list in wanted {
        group.addTask {
          do { return (list, Result<[Album], any Error>.success(try await ask(list))) } catch {
            return (list, .failure(error))
          }
        }
      }
      for await (list, answer) in group { answers[list] = answer }
    }
    // Giving up is not a failure of the lists.
    try Task.checkCancellation()
    var new = self
    var error: (any Error)?
    for list in wanted {
      switch answers[list] {
      case .success(let albums):
        new.lists[list] = albums
        if list == .random { new.day = today }
      case .failure(let problem): error = error ?? problem
      case nil: continue
      }
    }
    return (new, error)
  }
}

public enum Shelf: CaseIterable, Sendable { case added, mostPlayed, rediscover, random }

public struct Anniversary: Hashable, Sendable {
  public let album: Album
  public let years: Int
}

/// The first page of the app, with the same sections as the desktop's. Those without music are empty or missing.
public struct Home: Hashable, Sendable {
  public struct Row: Hashable, Sendable {
    public let shelf: Shelf
    public let albums: [Album]
  }

  public private(set) var featured: Album?
  public private(set) var recent: [Album] = []
  public private(set) var onThisDay: [Anniversary] = []
  public private(set) var shelves: [Row] = []

  private static let recentCount = 6
  private static let forgottenAfter: TimeInterval = 30 * 86_400

  public init() {}

  public init(
    _ lists: HomeLists, library: [Album], account: String, now: Date, timeZone: TimeZone
  ) {
    func list(_ which: AlbumList) -> [Album] { lists.lists[which] ?? [] }
    let today = LocalDate(now, in: timeZone)
    let lately = Set(list(.recent).map(\.id))
    let liked = list(.starred) + list(.rated).filter { $0.userRating > 0 }
    let forgotten = liked.filter { album in
      album.playedAt.map { now.timeIntervalSince($0) >= Self.forgottenAfter }
        ?? !lately.contains(album.id)
    }.unique(by: \.id).sorted { $0.id < $1.id }
    let featured = Self.ofTheDay(forgotten.isEmpty ? list(.random) : forgotten, account, today)
    self.featured = featured
    recent = Array(
      list(.recent).map { ($0, $0.playedAt ?? .distantPast) }.sorted { $0.1 > $1.1 }
        .prefix(Self.recentCount).map(\.0))
    onThisDay = library.compactMap { album in
      album.originalReleaseDate?.yearsAgo(today).map { Anniversary(album: album, years: $0) }
    }.sorted { $0.years < $1.years }
    shelves = Shelf.allCases.map { shelf in
      switch shelf {
      case .added: Row(shelf: shelf, albums: list(.added))
      case .mostPlayed: Row(shelf: shelf, albums: list(.mostPlayed))
      case .rediscover: Row(shelf: shelf, albums: forgotten.filter { $0.id != featured?.id })
      case .random: Row(shelf: shelf, albums: list(.random))
      }
    }.filter { !$0.albums.isEmpty }
  }

  public var isEmpty: Bool { self == Home() }

  /// The same one all day, and another tomorrow. The number of the account is the one Android gives it, so both
  /// phones show the same; the one of Swift changes every time the app opens.
  private static func ofTheDay(_ albums: [Album], _ account: String, _ today: LocalDate) -> Album? {
    let sorted = albums.unique(by: \.id).sorted { $0.id < $1.id }
    if sorted.isEmpty { return nil }
    let number = account.utf16.reduce(Int32(0)) { $0 &* 31 &+ Int32($1) }
    return sorted[(Int(number) + today.sinceEpoch).remainder(dividingBy: sorted.count)]
  }
}

extension ItemDate {
  public func yearsAgo(_ today: LocalDate) -> Int? {
    guard let year, year < today.year, month == today.month, day == today.day else { return nil }
    return today.year - year
  }
}

public func greeting(hour: Int) -> String {
  switch hour {
  case 5...11: "Good morning"
  case 12...17: "Good afternoon"
  default: "Good evening"
  }
}

private let weekdays = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"]
private let months = [
  "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
]

public func ago(_ played: Date, now: Date, timeZone: TimeZone) -> String {
  let then = LocalDate(played, in: timeZone)
  let today = LocalDate(now, in: timeZone)
  let minutes = Int(now.timeIntervalSince(played) / 60)
  switch today.sinceEpoch - then.sinceEpoch {
  case ...0: return minutes < 1 ? "NOW" : minutes < 60 ? "\(minutes)M AGO" : "\(minutes / 60)H AGO"
  case 1: return "YESTERDAY"
  case 2...6: return weekdays[then.weekday]
  default:
    let day = "\(months[then.month - 1]) \(then.day)"
    return then.year == today.year ? day : "\(day) \(then.year)"
  }
}
