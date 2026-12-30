import Foundation
import LoomCore

/// The lists made for each person. They are made on the phone from the library, once a day.
@Observable
final class ForYou {
  /// Only those with songs.
  private(set) var mixes: [Mix] = []
  /// Songs that someone is not interested in, the last one first.
  private(set) var hidden: [Song] = []

  private nonisolated struct Daily: Codable {
    var day: Int
    var mixes: [Mix]
  }

  @ObservationIgnored private let library: Library
  @ObservationIgnored private let plays: Plays
  @ObservationIgnored private let turn = Turn()
  @ObservationIgnored private var isRead = false
  /// Also with the hidden songs, so that undoing it puts them back in their place.
  @ObservationIgnored private var daily: Daily?

  init(_ library: Library, _ plays: Plays) {
    self.library = library
    self.plays = plays
  }

  /// Shows what there is, and makes the lists of today if they are missing.
  func open() async {
    await turn { [self] in
      await read()
      let today = Self.today
      if daily?.day == today { return }
      await library.openCatalog()
      await library.openStars()
      guard let catalog = library.index?.catalog, !catalog.songs.isEmpty else { return }
      let now = Int(Date.now.timeIntervalSince1970 * 1000)
      let heard = await plays.since(now - Self.memory)
      let new = await Self.lists(
        catalog, heard, library.starred, Set(hidden.map(\.id)), day: today, now: now)
      daily = new
      show()
      await library.files.write(new, to: Self.name)
    }
  }

  /// The song leaves the lists at once, and is not suggested until this is undone.
  @discardableResult
  func hide(_ song: Song, _ isHidden: Bool = true) -> Task<Void, Never> {
    hidden.removeAll { $0.id == song.id }
    if isHidden { hidden.insert(song, at: 0) }
    show()
    return Task {
      await turn { [self] in await library.files.write(hidden, to: Self.unwanted) }
    }
  }

  private func read() async {
    if isRead { return }
    isRead = true
    let kept: [Song] = await library.files.read(Self.unwanted) ?? []
    // Someone may have hidden another one meanwhile.
    hidden += kept.filter { old in !hidden.contains { $0.id == old.id } }
    daily = await library.files.read(Self.name)
    show()
  }

  private func show() {
    let unwanted = Set(hidden.map(\.id))
    mixes = (daily?.mixes ?? []).compactMap { mix in
      var mix = mix
      mix.songs.removeAll { unwanted.contains($0.id) }
      return mix.songs.isEmpty ? nil : mix
    }
  }

  @concurrent private static func lists(
    _ catalog: Catalog, _ plays: [PlayRecord], _ starred: Set<String>, _ hidden: Set<String>,
    day: Int, now: Int
  ) async -> Daily {
    let taste = Taste(
      history: plays.map(Heard.init), songs: catalog.songs, starred: starred, hidden: hidden,
      now: now)
    return Daily(
      day: day, mixes: taste.lists(seed: day, pictures: Taste.pictures(catalog.artists)))
  }

  /// A new day starts at four in the morning, not in the middle of a night out.
  private static var today: Int {
    LocalDate(.now.addingTimeInterval(-4 * 3600), in: .current).sinceEpoch
  }

  private static let name = "daily"
  private static let unwanted = "hidden"
  /// What was heard before does not say much. In milliseconds.
  private static let memory = 400 * 24 * 3_600_000
}
