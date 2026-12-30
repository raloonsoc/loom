import Foundation
import LoomCore

/// The lists made for each person. They are made on the phone from the library, once a day.
@Observable
final class ForYou {
  /// Only those with songs.
  private(set) var mixes: [Mix] = []

  private nonisolated struct Daily: Codable {
    var day: Int
    var mixes: [Mix]
  }

  @ObservationIgnored private let library: Library
  @ObservationIgnored private let turn = Turn()
  @ObservationIgnored private var day: Int?

  init(_ library: Library) { self.library = library }

  /// Shows what there is, and makes the lists of today if they are missing.
  func open() async {
    await turn { [self] in
      if day == nil, let kept: Daily = await library.files.read(Self.name) { show(kept) }
      let today = Self.today
      if day == today { return }
      await library.openCatalog(noOlderThan: Self.recentEnough)
      await library.openStars()
      guard let catalog = library.index?.catalog, !catalog.songs.isEmpty else { return }
      let new = await Self.lists(catalog, library.starred, today)
      show(new)
      await library.files.write(new, to: Self.name)
    }
  }

  private func show(_ daily: Daily) {
    day = daily.day
    mixes = daily.mixes.filter { !$0.songs.isEmpty }
  }

  @concurrent private static func lists(
    _ catalog: Catalog, _ starred: Set<String>, _ day: Int
  ) async -> Daily {
    let taste = Taste(
      history: [], songs: catalog.songs, starred: starred, hidden: [],
      now: Int(Date.now.timeIntervalSince1970 * 1000))
    return Daily(
      day: day, mixes: taste.lists(seed: day, pictures: Taste.pictures(catalog.artists)))
  }

  /// A new day starts at four in the morning, not in the middle of a night out.
  private static var today: Int {
    LocalDate(.now.addingTimeInterval(-4 * 3600), in: .current).sinceEpoch
  }

  private static let recentEnough: TimeInterval = 6 * 3600
  private static let name = "daily"
}
