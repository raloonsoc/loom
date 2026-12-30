import Foundation
import Synchronization
import Testing

@testable import LoomCore

struct HomeTests {
  private static let madrid = TimeZone(identifier: "Europe/Madrid") ?? .gmt
  private static let hour: TimeInterval = 3600
  private static let day = 24 * hour
  /// 29 December 2026 at 21:00.
  private static let now = LocalDate(2026, 12, 29).start(in: madrid) + 21 * hour

  private struct NoAnswer: Error {}

  private func album(
    _ id: String, daysAgo: Double? = nil, rating: Int = 0, date: ItemDate? = nil
  ) -> Album {
    Album(
      id: id, name: "Album \(id)",
      played: daysAgo.map { (Self.now - $0 * Self.day).formatted(.iso8601) }, userRating: rating,
      originalReleaseDate: date)
  }

  private func home(
    _ lists: [AlbumList: [Album]] = [:], library: [Album] = [], at now: Date = now
  ) -> Home {
    Home(
      HomeLists(day: 0, lists: lists), library: library, account: "me@server", now: now,
      timeZone: Self.madrid)
  }

  private func rediscovered(_ home: Home) -> [String] {
    home.shelves.first { $0.shelf == .rediscover }?.albums.map(\.id) ?? []
  }

  @Test func sectionsWithoutMusicAreLeftOut() {
    #expect(home() == Home())
    let some = home([.added: [album("1")], .mostPlayed: []])
    #expect(some.shelves == [Home.Row(shelf: .added, albums: [album("1")])])
    #expect(some.featured == nil)
  }

  @Test func shelvesKeepTheOrderOfTheDesktop() {
    let all = home([
      .random: [album("r")], .starred: [album("s1"), album("s2")], .mostPlayed: [album("m")],
      .added: [album("a")],
    ])
    #expect(all.shelves.map(\.shelf) == [.added, .mostPlayed, .rediscover, .random])
  }

  @Test func aFailedListDoesNotHideTheOthers() async throws {
    let old = HomeLists(day: 1, lists: [.added: [album("old")], .recent: [album("before")]])
    let (fresh, error) = try await old.refreshed(today: 2) { [self] list in
      if [.recent, .rated].contains(list) { throw NoAnswer() }
      return [album(list.rawValue)]
    }
    #expect(error is NoAnswer)
    #expect(fresh.lists[.added]?.map(\.id) == ["newest"])
    #expect(fresh.lists[.recent]?.map(\.id) == ["before"])
    #expect(fresh.lists[.rated] == nil)
  }

  @Test func randomPicksLastTheWholeDay() async throws {
    let turn = Atomic(0)
    func refreshed(_ lists: HomeLists, _ today: Int, all: Bool = false) async throws -> HomeLists {
      let turn = turn.load(ordering: .relaxed)
      return try await lists.refreshed(today: today, all: all) { [self] list in
        [album("\(list.rawValue)\(turn)")]
      }.lists
    }
    func random(_ lists: HomeLists) -> String? { lists.lists[.random]?.first?.id }
    let first = try await refreshed(HomeLists(), 5)
    turn.add(1, ordering: .relaxed)
    let later = try await refreshed(first, 5)
    #expect(random(later) == "random0")
    #expect(later.lists[.added]?.first?.id == "newest1")
    #expect(random(try await refreshed(later, 5, all: true)) == "random1")
    #expect(random(try await refreshed(later, 6)) == "random1")
    // Without an answer today, the next time asks again.
    let failed = try await first.refreshed(today: 6) { _ in throw NoAnswer() }.lists
    #expect(random(try await refreshed(failed, 6)) == "random1")
  }

  @Test func featuresAForgottenFavorite() throws {
    let lists: [AlbumList: [Album]] = [
      .starred: [album("yesterday", daysAgo: 1), album("old", daysAgo: 40), album("never")],
      .rated: [album("loved", daysAgo: 90, rating: 5), album("unrated", daysAgo: 90)],
      .random: [album("any")],
    ]
    let today = home(lists)
    let shown = rediscovered(today) + [try #require(today.featured).id]
    #expect(shown.sorted() == ["loved", "never", "old"])
    #expect(home(lists, at: Self.now - 12 * Self.hour).featured == today.featured)
    let week = (0..<7).map { home(lists, at: Self.now + Double($0) * Self.day).featured?.id }
    #expect(Set(week).count > 1)
  }

  @Test func featuresAnythingWhenNothingIsForgotten() {
    let today = home([.starred: [album("fresh", daysAgo: 2)], .random: [album("any")]])
    #expect(today.featured?.id == "any")
    #expect(rediscovered(today).isEmpty)
  }

  /// Some servers list what was played lately but not when.
  @Test func whatWasPlayedLatelyIsNotForgotten() throws {
    let today = home([
      .starred: [album("lately"), album("a"), album("b"), album("old", daysAgo: 60)],
      .recent: [album("lately"), album("old", daysAgo: 60)],
    ])
    let shown = rediscovered(today) + [try #require(today.featured).id]
    #expect(shown.sorted() == ["a", "b", "old"])
  }

  @Test func lastPlayedFirst() {
    let recent = (1...9).map { album("\($0)", daysAgo: Double(10 - $0)) } + [album("unknown")]
    #expect(home([.recent: recent]).recent.map(\.id) == ["9", "8", "7", "6", "5", "4", "3"])
  }

  @Test func anniversaries() {
    let library = [
      album("b", date: ItemDate(year: 1996, month: 12, day: 29)),
      album("a", date: ItemDate(year: 2025, month: 12, day: 29)),
      album("today", date: ItemDate(year: 2026, month: 12, day: 29)),
      album("eve", date: ItemDate(year: 1996, month: 12, day: 28)),
      album("year", date: ItemDate(year: 1996)), album("none"),
    ]
    let found = home(library: library).onThisDay
    #expect(found.map(\.album.id) == ["a", "b"])
    #expect(found.map(\.years) == [1, 30])
    #expect(ItemDate(year: 2000, month: 2, day: 29).yearsAgo(LocalDate(2026, 2, 28)) == nil)
  }

  @Test func greetings() {
    #expect(
      [4, 5, 11, 12, 17, 18].map(greeting) == [
        "Good evening", "Good morning", "Good morning", "Good afternoon", "Good afternoon",
        "Good evening",
      ])
  }

  @Test func howLongAgo() {
    let lastYear = LocalDate(2025, 12, 29).start(in: Self.madrid) + 21 * Self.hour
    let times =
      [20, 5 * 60, 3 * Self.hour, 22 * Self.hour, 4 * Self.day, 28 * Self.day].map {
        Self.now - $0
      } + [lastYear]
    #expect(
      times.map { ago($0, now: Self.now, timeZone: Self.madrid) } == [
        "NOW", "5M AGO", "3H AGO", "YESTERDAY", "FRI", "DEC 1", "DEC 29 2025",
      ])
    #expect(Album(id: "1", played: "last tuesday").playedAt == nil)
    let played = Album(id: "1", played: "2026-12-04T21:14:03+01:00").playedAt
    #expect(played == date("2026-12-04T20:14:03Z") && played != nil)
    #expect(date("2026-12-04T20:14:03.123456789Z") != nil)
  }

  /// The one of the day is the same on both phones: Android says 545978091 for this account.
  @Test func theAccountHasTheNumberAndroidGivesIt() {
    let albums = (0..<1000).map { album(String(format: "%04d", $0)) }
    let number = 545_978_091 + LocalDate(2026, 12, 29).sinceEpoch
    #expect(
      home([.random: albums]).featured?.id == String(format: "%04d", (number % 1000 + 1000) % 1000))
  }

  @Test func everyDayOfTheCalendarComesBack() {
    #expect(LocalDate(1970, 1, 1).sinceEpoch == 0)
    #expect(LocalDate(2026, 12, 29).weekday == 2)
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = .gmt
    for day in stride(from: -100_000, to: 200_000, by: 37) {
      let date = LocalDate(sinceEpoch: day)
      #expect(date.sinceEpoch == day)
      let parts = calendar.dateComponents(
        [.year, .month, .day], from: Date(timeIntervalSince1970: Double(day) * Self.day))
      #expect(parts.month == date.month && parts.day == date.day)
    }
  }
}
