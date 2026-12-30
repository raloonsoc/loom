import Foundation
import LoomCore

/// The albums of Listen now. The last answer is kept to have something to show at once.
@Observable
final class HomePage {
  private(set) var home = Home()
  /// What went wrong the last time, even if there is something to show.
  private(set) var error: (any Error)?
  private(set) var isLoading = true
  /// When the page was put together.
  private(set) var now = Date.now

  @ObservationIgnored private let library: Library
  /// Decides, with the day, which album is featured.
  @ObservationIgnored private let account: UUID
  @ObservationIgnored private let turn = Turn()
  @ObservationIgnored private var lists: HomeLists?
  @ObservationIgnored private var readAt = Date.distantPast

  init(_ library: Library, account: UUID) {
    self.library = library
    self.account = account
  }

  /// Shows what there is, and reads it again if it is old.
  func open() async {
    await turn { [self] in await read(all: false) }
    // The whole library is only needed for the anniversaries, so once a day is enough.
    await library.openCatalog(noOlderThan: Self.day)
    await turn { [self] in await show() }
  }

  /// Reads everything again, and draws other random albums.
  func refresh() async {
    await turn { [self] in await read(all: true) }
  }

  private func read(all: Bool) async {
    var old = HomeLists()
    if let lists {
      old = lists
    } else {
      old = await library.files.read(Self.name) ?? old
      lists = old
      await show()
    }
    if !all, (0...Self.fresh).contains(Date.now.timeIntervalSince(readAt)) { return await show() }
    isLoading = true
    defer { isLoading = false }
    let today = LocalDate(.now, in: .current).sinceEpoch
    do {
      let (new, problem) = try await old.refreshed(today: today, all: all) { [library] in
        try await library.albums($0, size: Self.size)
      }
      lists = new
      if problem == nil { readAt = .now }
      await show()
      error = problem
      if new != old { await library.files.write(new, to: Self.name) }
    } catch {
      self.error = error
    }
  }

  private func show() async {
    let now = Date.now
    home = await Self.home(
      lists ?? HomeLists(), library.index?.albums ?? [], account.uuidString, now)
    self.now = now
  }

  @concurrent private static func home(
    _ lists: HomeLists, _ library: [Album], _ account: String, _ now: Date
  ) async -> Home {
    Home(lists, library: library, account: account, now: now, timeZone: .current)
  }

  private nonisolated static let size = 12
  private static let fresh: TimeInterval = 120
  private static let day: TimeInterval = 86_400
  private static let name = "home"
}
