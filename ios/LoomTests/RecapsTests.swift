import Foundation
import LoomCore
import Testing
import UIKit

@testable import Loom

extension AppTests {
  @MainActor
  final class RecapsTests {
    private let server: SampleServer
    private let folder = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let plays: Plays
    private let recaps: Recaps

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      let client = SubsonicClient(server: address, user: "me", password: "secret")
      let files = AccountFiles(UUID(), in: folder)
      plays = Plays(client, files)
      recaps = Recaps(Library(client, files), plays)
      server.answer("scrobble") { _ in #""version":"1""# }
    }

    deinit {
      server.stop()
      try? FileManager.default.removeItem(at: folder)
    }

    /// Twelve days in March, with five songs in each.
    private func listen(in year: Int) async {
      for day in 1...12 {
        let start = LocalDate(year, 3, day).start(in: .current).timeIntervalSince1970 * 1000
        for song in 1...5 {
          await plays.record(
            PlayRecord(
              song: "s\(song)", title: "Song \(song)", artist: "Artist",
              started: Int(start) + (12 * 60 + song * 5) * 60_000, listened: 180_000, done: true,
              length: 180_000))
        }
      }
    }

    @Test func itIsOnlyThereInTheFirstDaysOfDecember() async throws {
      await listen(in: 2026)
      await recaps.open(on: LocalDate(2026, 11, 30))
      #expect(recaps.current == nil)
      await recaps.open(on: LocalDate(2026, 12, 1))
      let recap = try #require(recaps.current)
      #expect(recap.year == 2026 && recap.minutes == 180 && recap.artist.name == "Artist")
      #expect(
        RecapPage.all(of: recap) == [
          .days, .star, .topSongs, .streak(try #require(recap.streak)), .hours, .share,
        ])
      await recaps.open(on: LocalDate(2026, 12, 15))
      #expect(recaps.current == nil)
    }

    @Test func thereIsNoneWithoutEnoughToTell() async throws {
      await plays.record(PlayRecord(song: "s", title: "S", started: 0, listened: 1, done: true))
      await recaps.open(on: LocalDate(2026, 12, 1))
      #expect(recaps.current == nil)
    }

    @Test func thePictureHasEverythingAtItsSize() async throws {
      await listen(in: 2026)
      await recaps.open(on: LocalDate(2026, 12, 1))
      let picture = RecapPicture(recap: try #require(recaps.current), pictures: [:])
      let image = try #require(UIImage(data: try picture.png()))
      #expect(image.size.width == 1080 && image.size.height > 700)
    }
  }
}
