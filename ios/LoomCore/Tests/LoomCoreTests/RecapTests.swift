import Foundation
import Testing

@testable import LoomCore

struct RecapTests {
  private static let madrid = TimeZone(identifier: "Europe/Madrid") ?? .gmt

  private static func play(
    _ title: String, _ artist: String?, _ at: Date, id: String? = nil
  ) -> PlayRecord {
    let id = id ?? title
    return PlayRecord(
      song: id, title: title, artist: artist, cover: "c-\(id)",
      started: Int(at.timeIntervalSince1970 * 1000), listened: 180_000, done: true,
      length: 180_000)
  }

  private static func at(
    _ month: Int, _ day: Int, _ hour: Int = 23, _ minute: Int = 0, year: Int = 2027
  ) -> Date {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = madrid
    let parts = DateComponents(year: year, month: month, day: day, hour: hour, minute: minute)
    return calendar.date(from: parts) ?? .distantPast
  }

  /// Ten days in March, one song after another, with "One" twice each day.
  private static let march: [PlayRecord] = (1...10).flatMap { day in
    ["One", "Two", "One", "Three", "Four", "Five"].enumerated().map { i, title in
      play(title, title == "Five" ? "Rosa, Leo" : "Mora", at(3, day, 23, i * 5))
    }
  }

  private func recap(_ plays: [PlayRecord], _ catalog: Catalog = Catalog()) -> Recap? {
    Recap(2027, plays: plays, catalog: catalog, timeZone: Self.madrid)
  }

  private func changed(_ change: (inout PlayRecord) -> Void) -> [PlayRecord] {
    Self.march.map { play in
      var play = play
      change(&play)
      return play
    }
  }

  @Test func countsTheYear() throws {
    let recap = try #require(recap(Self.march))
    #expect(recap.minutes == 180)
    #expect(recap.days.count == 334)
    #expect(recap.songs[0].song.title == "One" && recap.songs[0].plays == 20)
    #expect(recap.artists == ["Mora", "Rosa"])
    #expect(recap.artist.plays == 50 && recap.artist.songs == 4 && recap.artist.days == 10)
    #expect(recap.hours[23] == 180)
    #expect(recap.streak == Recap.Streak(from: LocalDate(2027, 3, 1), to: LocalDate(2027, 3, 10)))
    #expect(recap.months[2]?.title == "One")
    #expect(recap.months.count { $0 != nil } == 1)
    #expect(recap.craze == nil)
    #expect(recap.playlist.isEmpty)
  }

  @Test func onlyThisYearUpToNovember() {
    let outside = [Self.at(12, 1, 0), Self.at(1, 1, 0) - 1, Self.at(1, 1, 0, year: 2024)]
      .flatMap { at in (0..<30).map { Self.play("Other", "X", at + Double($0) / 1000) } }
    #expect(recap(Self.march + outside)?.songs[0].song.title == "One")
    let edges = [Self.at(1, 1, 0), Self.at(11, 30, 23, 59)].map { Self.play("In", "X", $0) }
    #expect(recap(Self.march + outside + edges)?.minutes == 60 * 3 + 6)
  }

  @Test func tooLittleIsNothing() {
    #expect(recap([]) == nil)
    #expect(recap(Array(Self.march.prefix(20))) == nil)
    let same = (0..<80).map { Self.play("Same", "Mora", Self.at(5, 1, 0) + Double($0) * 240) }
    #expect(recap(same) == nil)
    #expect(recap(changed { $0.done = false }) == nil)
    #expect(recap(changed { $0.artist = nil }) == nil)
  }

  @Test func aNewIdIsTheSameSong() throws {
    let moved = Self.march.enumerated().map { i, play in
      var play = play
      if i % 2 == 0 { play.song += "-old" }
      return play
    }
    let catalog = Catalog(
      songs: [
        Song(id: "new", title: "One", artist: "Mora", coverArt: "now", duration: 180),
        Song(id: "Two", title: "Another", artist: "Mora"),
      ],
      artists: [Artist(id: "a", name: "MORA", coverArt: "photo")])
    let recap = try #require(recap(moved, catalog))
    #expect(recap.songs[0].plays == 20)
    #expect(recap.songs[0].song.coverArt == "now")
    // An id given to another song since then does not count.
    #expect(recap.songs.first { $0.song.id == "Two" }?.song.title == "Two")
    #expect(recap.artist.name == "MORA" && recap.artist.picture == "photo")
    #expect(recap.playlist.map(\.id) == ["new"])
  }

  @Test func aNameWithACommaStaysWhole() {
    let plays = changed { $0.artist = "Tyler, The Creator" }
    #expect(recap(plays)?.artist.name == "Tyler")
    let catalog = Catalog(artists: [Artist(id: "t", name: "Tyler, The Creator")])
    #expect(recap(plays, catalog)?.artist.name == "Tyler, The Creator")
  }

  @Test func crazes() {
    let craze = (0..<7).map { Self.play("Two", "Mora", Self.at(6, 3, 10) + Double($0) * 240) }
    let found = recap(Self.march + craze)?.craze
    #expect(found?.song.title == "Two")
    #expect(found?.on == LocalDate(2027, 6, 3))
    #expect(found?.times == 7)
  }

  @Test func onlyInEarlyDecember() {
    #expect(Recap.year(on: LocalDate(2027, 11, 30)) == nil)
    #expect(Recap.year(on: LocalDate(2027, 12, 1)) == 2027)
    #expect(Recap.year(on: LocalDate(2028, 12, 14)) == 2028)
    #expect(Recap.year(on: LocalDate(2027, 12, 15)) == nil)
  }

  /// Leap years and more than one lifetime of listening in a year.
  @Test func aBigLeapYear() throws {
    let start = Self.at(1, 1, 0, year: 2028)
    let plays = (0..<54_000).map {
      Self.play("S\($0 * 7919 % 900)", "A\($0 % 90)", start + Double($0) * 540)
    }
    let recap = try #require(
      Recap(2028, plays: plays, catalog: Catalog(), timeZone: Self.madrid))
    #expect(recap.days.count == 335)
    #expect(recap.streak?.days == 335)
  }
}
