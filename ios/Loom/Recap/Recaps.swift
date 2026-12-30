import Foundation
import LoomCore

/// The summary of the year. Nothing is kept from one year to the next: in the first days of December it
/// is worked out from the history.
@Observable
final class Recaps {
  /// Nil when it is not the time, or when there is too little to tell.
  private(set) var current: Recap?

  /// What it was made from. Without changes, it is not made again.
  private struct Source: Equatable {
    let year: Int
    let changes: Int
    let readAt: Int?
  }

  @ObservationIgnored private let library: Library
  @ObservationIgnored private let plays: Plays
  @ObservationIgnored private let turn = Turn()
  @ObservationIgnored private var source: Source?

  init(_ library: Library, _ plays: Plays) {
    self.library = library
    self.plays = plays
  }

  func open(on today: LocalDate = LocalDate(.now, in: .current)) async {
    await turn { [self] in
      guard let year = Recap.year(on: today) else {
        current = nil
        source = nil
        return
      }
      // It says what things are called now, but without a connection the history is enough.
      if library.index == nil { await library.openCatalog() }
      let catalog = library.index?.catalog
      let new = Source(year: year, changes: plays.changes, readAt: catalog?.readAt)
      if new == source { return }
      let heard = await plays.between(
        Self.start(of: Recap.first(year)), Self.start(of: Recap.last(year).adding(days: 1)))
      current = await Self.recap(year, heard, catalog ?? Catalog())
      source = new
    }
  }

  /// In milliseconds since 1970.
  private static func start(of day: LocalDate) -> Int {
    Int(day.start(in: .current).timeIntervalSince1970 * 1000)
  }

  @concurrent private static func recap(
    _ year: Int, _ plays: [PlayRecord], _ catalog: Catalog
  ) async -> Recap? {
    Recap(year, plays: plays, catalog: catalog, timeZone: .current)
  }
}

extension Recap {
  var name: String { "Your \(String(year))" }

  /// One of each album, the most played first.
  var covers: [String] {
    let all = songs.map(\.song) + [craze?.song].compactMap(\.self) + months.compactMap(\.self)
    var albums: Set<String> = []
    var covers: [String] = []
    for song in all + playlist.prefix(20) {
      guard let cover = song.coverArt, albums.insert(song.albumId ?? cover).inserted,
        !covers.contains(cover)
      else { continue }
      covers.append(cover)
    }
    return Array(covers.prefix(24))
  }
}
