import Foundation
import LoomCore
import Testing

@testable import Loom

extension AppTests {
  @MainActor
  final class ListenNowTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let folder = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let account = UUID()
    private let files: AccountFiles
    private let library: Library
    private let plays: Plays

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      files = AccountFiles(account, in: folder)
      library = Library(client, files)
      plays = Plays(client, files)
    }

    deinit {
      server.stop()
      try? FileManager.default.removeItem(at: folder)
    }

    /// The lists by their type, and the whole library as the one by name.
    private func serve(_ lists: [String: [String]], starred: [String] = []) {
      let today = LocalDate(.now, in: .current)
      let date = #"{"year":\#(today.year - 3),"month":\#(today.month),"day":\#(today.day)}"#
      server.answer("getAlbumList2") { asked in
        let isAll = asked["type"] == "alphabeticalByName"
        let albums = (lists[asked["type"] ?? ""] ?? []).map { id in
          let extra = isAll ? #","originalReleaseDate":\#(date)"# : ""
          return #"{"id":"\#(id)","name":"\#(id)","artist":"\#(id)"\#(extra)}"#
        }
        return #""albumList2":{"album":[\#(albums.joined(separator: ","))]}"#
      }
      server.answer("getArtists") { _ in #""artists":{}"# }
      server.answer("search3") { asked in
        let songs = (0..<24).map { number in
          let heart = starred.contains("s\(number)") ? #","starred":"2020-01-01T00:00:00Z""# : ""
          return #"{"id":"s\#(number)","artist":"Artist \#(number % 3)"\#(heart)}"#
        }
        let isFirst = asked["songOffset"] == "0"
        return #""searchResult3":{"song":[\#(isFirst ? songs.joined(separator: ",") : "")]}"#
      }
      let songs = starred.map { #"{"id":"\#($0)","starred":"2020-01-01T00:00:00Z"}"# }
      server.answer("getStarred2") { _ in
        #""starred2":{"song":[\#(songs.joined(separator: ","))]}"#
      }
    }

    private func restarted() -> HomePage { HomePage(Library(client, files), account: account) }

    // MARK: - Albums

    @Test func theSectionsComeInTheirOrder() async throws {
      serve([
        "newest": ["n"], "frequent": ["f"], "recent": ["r"], "random": ["x"],
        "starred": ["s1", "s2"],
        "alphabeticalByName": ["old"],
      ])
      let page = HomePage(library, account: account)
      #expect(page.isLoading)
      await page.open()
      #expect(!page.isLoading && page.error == nil)
      #expect(["s1", "s2"].contains(page.home.featured?.id))
      #expect(page.home.recent.map(\.id) == ["r"])
      #expect(page.home.onThisDay.map(\.years) == [3])
      #expect(page.home.shelves.map(\.shelf) == [.added, .mostPlayed, .rediscover, .random])
    }

    @Test func whatTheServerCannotFillIsNotThere() async throws {
      serve(["newest": ["n"]])
      let page = HomePage(library, account: account)
      await page.open()
      #expect(page.home.shelves.map(\.shelf) == [.added])
      #expect(page.home.featured == nil && page.home.recent.isEmpty && page.home.onThisDay.isEmpty)
    }

    @Test func theLastAnswerIsShownWithoutConnection() async throws {
      serve(["newest": ["n"], "alphabeticalByName": ["old"]])
      await HomePage(library, account: account).open()
      server.goDown(true)
      let later = restarted()
      await later.open()
      #expect(later.error != nil && !later.isLoading)
      #expect(later.home.shelves.map(\.shelf) == [.added])
      #expect(later.home.onThisDay.map(\.album.id) == ["old"])
    }

    @Test func aFailedPageCanBeAskedForAgain() async throws {
      serve(["newest": ["n"]])
      server.goDown(true)
      let page = HomePage(library, account: account)
      await page.open()
      #expect(page.home.isEmpty && page.error != nil)
      server.goDown(false)
      await page.refresh()
      #expect(!page.home.isEmpty && page.error == nil)
    }

    @Test func onlyPullingAsksAgainAtOnce() async throws {
      serve(["random": ["x"]])
      let page = HomePage(library, account: account)
      func draws() -> Int {
        server.requests(to: "getAlbumList2").count { $0["type"] == "random" }
      }
      await page.open()
      await page.open()
      #expect(draws() == 1)
      #expect(server.requests(to: "getArtists").count == 1)
      await page.refresh()
      #expect(draws() == 2)
    }

    @Test func leavingThePageDoesNotStopIt() async throws {
      serve(["newest": ["n"]])
      let page = HomePage(library, account: account)
      let opening = Task { await page.open() }
      opening.cancel()
      await opening.value
      #expect(page.error == nil && !page.home.isEmpty)
    }

    // MARK: - Songs

    @Test func theMixesLastAllDay() async throws {
      serve([:], starred: ["s1", "s2", "s3"])
      let suggestions = ForYou(library, plays)
      await suggestions.open()
      let mixes = suggestions.mixes
      #expect(mixes.first?.name == "Mix 1")
      // Nothing has been played twice, so there is no "On repeat".
      #expect(mixes.map(\.id).suffix(1) == [Mix.forgotten])
      #expect(mixes.last.map { Set($0.songs.map(\.id)) } == ["s1", "s2", "s3"])
      server.goDown(true)
      let later = ForYou(Library(client, files), plays)
      await later.open()
      #expect(later.mixes == mixes)
    }

    @Test func whatIsHeardAgainAndAgainIsSuggested() async throws {
      serve([:])
      let now = Int(Date.now.timeIntervalSince1970 * 1000)
      for (song, ago) in [("s1", 1), ("s1", 2), ("s2", 3)] {
        await plays.record(
          PlayRecord(
            song: song, title: song, artist: "Artist", started: now - ago * 3_600_000,
            listened: 100_000, done: true, length: 100_000, ended: Left.finished.rawValue))
      }
      let suggestions = ForYou(library, plays)
      await suggestions.open()
      let repeated = suggestions.mixes.first { $0.id == Mix.onRepeat }
      #expect(repeated?.songs.map(\.id) == ["s1"])
    }

    @Test func whatNobodyWantsLeavesTheLists() async throws {
      serve([:], starred: ["s1", "s2", "s3"])
      let suggestions = ForYou(library, plays)
      await suggestions.open()
      let before = suggestions.mixes
      let song = try #require(before.last?.songs.first)
      await suggestions.hide(song).value
      #expect(!suggestions.mixes.contains { $0.songs.contains { $0.id == song.id } })
      #expect(suggestions.hidden == [song])
      let later = ForYou(Library(client, files), plays)
      await later.open()
      #expect(later.hidden == [song] && later.mixes == suggestions.mixes)
      later.hide(song, false)
      #expect(later.hidden.isEmpty && later.mixes == before)
    }

    @Test func aHeartGivenElsewhereComesWhenPulling() async throws {
      serve([:], starred: ["s1"])
      await library.openStars()
      serve([:], starred: ["s1", "s2"])
      await library.openStars()
      #expect(library.starred == ["s1"])
      await library.openStars(again: true)
      #expect(library.starred == ["s1", "s2"])
    }

    @Test func theHeartsAreKnownWithoutConnection() async throws {
      serve([:], starred: ["s1"])
      await library.openStars()
      server.goDown(true)
      let later = Library(client, files)
      await later.openStars()
      #expect(later.starred == ["s1"])
    }

    @Test func anAlbumIsShownWithoutConnection() async throws {
      server.answer("getAlbum") { _ in #""album":{"id":"a","name":"A","song":[{"id":"1"}]}"# }
      let album = try JSONDecoder().decode(Album.self, from: Data(#"{"id":"a"}"#.utf8))
      var shown: [Album] = []
      try await library.open(album) { shown.append($0) }
      server.goDown(true)
      await #expect(throws: (any Error).self) {
        try await library.open(album) { shown.append($0) }
      }
      #expect(shown.map { $0.songs.map(\.id) } == [["1"], ["1"]])
    }

    // MARK: - Files

    @Test func nothingIsKeptOfAnAccountThatIsGone() async throws {
      await files.write(["a"], to: "some/name")
      #expect(await files.read("some/name") == ["a"])
      await files.erase()
      await files.write(["a"], to: "some/name")
      #expect(await files.read("some/name") as [String]? == nil)
      #expect(try FileManager.default.subpathsOfDirectory(atPath: folder.path()).count <= 1)
    }
  }
}
