import Foundation
import LoomCore
import SwiftUI
import Testing
import UIKit

@testable import Loom

extension AppTests {
  @MainActor
  final class LibraryTests {
    private let server: SampleServer
    private let client: SubsonicClient
    private let folder = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let files: AccountFiles
    private let library: Library

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      files = AccountFiles(UUID(), in: folder)
      library = Library(client, files)
    }

    deinit {
      server.stop()
      try? FileManager.default.removeItem(at: folder)
    }

    private func restarted() -> Library { Library(client, files) }

    /// As many albums as asked for, by the pages a client wants.
    private func serve(albums: Int) {
      server.answer("getAlbumList2") { asked in
        let from = Int(asked["offset"] ?? "") ?? 0
        let size = Int(asked["size"] ?? "") ?? 0
        let page = (from..<max(from, min(from + size, albums))).map {
          #"{"id":"\#($0)","name":"Album \#($0)","artist":"Artist \#($0)"}"#
        }
        return #""albumList2":{"album":[\#(page.joined(separator: ","))]}"#
      }
    }

    // MARK: - Albums

    @Test func aHugeListIsReadLittleByLittleToItsEnd() async throws {
      serve(albums: 10_000)
      let feed = library.feed(.sorted(.name))
      await feed.open()
      #expect(feed.albums.count == 100)
      #expect(server.requests(to: "getAlbumList2").count == 1)
      while feed.hasMore { await feed.more() }
      #expect(feed.albums.map(\.id) == (0..<10_000).map(String.init))
    }

    /// The real screen, moved to its bottom again and again.
    @Test(arguments: Settings.AlbumLayout.allCases)
    func theScreenOfAHugeListReachesItsEnd(layout: Settings.AlbumLayout) async throws {
      serve(albums: 10_000)
      let settings = Settings(MemoryDefaults())
      settings.albumLayout = layout
      let downloads = Downloads(
        client, files, Transfers(.ephemeral, in: folder), Extras(library, Covers()), settings,
        account: UUID(), in: folder)
      let scene = try #require(UIApplication.shared.connectedScenes.first as? UIWindowScene)
      let window = UIWindow(windowScene: scene)
      window.rootViewController = UIHostingController(
        rootView: NavigationStack { AlbumsScreen(source: .sorted(.name)) }
          .environment(library).environment(Covers()).environment(settings)
          .environment(downloads).environment(Playback(settings)))
      window.makeKeyAndVisible()
      defer { window.isHidden = true }
      let feed = library.feed(.sorted(.name))
      func scrolling(in view: UIView) -> UIScrollView? {
        view as? UIScrollView ?? view.subviews.lazy.compactMap(scrolling).first
      }
      // Only so that it does not wait forever: a slow computer needs more than half a minute.
      let limit = ContinuousClock.now + .seconds(120)
      while feed.albums.isEmpty, ContinuousClock.now < limit {
        try await Task.sleep(for: .milliseconds(20))
      }
      #expect(feed.albums.count == 100)
      let list = try #require(scrolling(in: window))
      while feed.hasMore, ContinuousClock.now < limit {
        list.contentOffset.y = max(list.contentSize.height - list.bounds.height, 0)
        try await Task.sleep(for: .milliseconds(20))
      }
      #expect(feed.albums.map(\.id) == (0..<10_000).map(String.init))
    }

    private func page(_ next: Int?, _ ids: String...) throws -> AlbumPage {
      let albums = ids.map { #"{"id":"\#($0)","name":"\#($0)"}"# }.joined(separator: ",")
      return AlbumPage(
        albums: try JSONDecoder().decode([Album].self, from: Data("[\(albums)]".utf8)), next: next)
    }

    private func feed(
      _ name: String = "feed", read: @escaping (Int) async throws -> AlbumPage
    ) -> AlbumFeed {
      AlbumFeed(files, name, read: read)
    }

    @Test func anAlbumThatMovesToTheNextPageIsShownOnce() async throws {
      let feed = feed { [self] in try $0 == 0 ? page(2, "1", "2") : page(nil, "2", "3") }
      await feed.open()
      await feed.more()
      #expect(feed.albums.map(\.id) == ["1", "2", "3"])
      #expect(!feed.hasMore)
    }

    @Test func albumsAreCountedOnlyWhenAllAreKnown() async throws {
      let feed = feed { [self] in try $0 == 0 ? page(2, "1", "2") : page(nil, "2", "3") }
      #expect(feed.total == nil)
      await feed.open()
      #expect(feed.total == nil)
      await feed.more()
      #expect(feed.total == 3)
    }

    @Test func whatWasKeptIsNotCounted() async throws {
      await feed { [self] _ in try page(nil, "1") }.open()
      let later = feed { _ in throw URLError(.timedOut) }
      await later.open()
      #expect(later.albums.map(\.id) == ["1"] && later.total == nil)
    }

    @Test func aPageWithNothingToShowIsSkipped() async throws {
      let feed = feed { [self] in try $0 < 4 ? page($0 + 2) : page(nil, "5") }
      await feed.open()
      #expect(feed.albums.map(\.id) == ["5"])
    }

    @Test func whatWasReadStaysWhenThereIsNoMore() async throws {
      var isBroken = true
      let feed = feed { [self] from in
        if from > 0, isBroken { throw URLError(.timedOut) }
        return try from == 0 ? page(1, "1") : page(nil, "2")
      }
      await feed.open()
      await feed.more()
      #expect(feed.albums.map(\.id) == ["1"] && feed.error != nil && feed.hasMore)
      isBroken = false
      await feed.more()
      #expect(feed.albums.map(\.id) == ["1", "2"] && feed.error == nil)
    }

    @Test func theFirstPageIsKeptForWhenThereIsNoConnection() async throws {
      let first = feed { [self] in try $0 == 0 ? page(1, "1") : page(nil, "2") }
      await first.open()
      await first.more()
      var isBroken = true
      let later = feed { [self] _ in
        if isBroken { throw URLError(.timedOut) }
        return try page(nil, "3")
      }
      await later.open()
      #expect(later.albums.map(\.id) == ["1"] && later.error != nil)
      isBroken = false
      await later.open()
      #expect(later.albums.map(\.id) == ["3"])
    }

    // MARK: - Pages

    @Test func theAlbumsOfAnArtistAreTogether() async throws {
      server.answer("getArtist") { _ in
        #"""
        "artist":{"id":"m","name":"Mora","album":[
          {"id":"1","name":"Estrella","artist":"Mora"},
          {"id":"2","name":"Estrella","artist":"Mora, Feid"}]}
        """#
      }
      var shown: Artist?
      try await library.openArtist("m") { shown = $0 }
      #expect(shown?.albums.map(\.ids) == [["1", "2"]])
    }

    /// Two albums, the oldest first as the server sends them, with a song each.
    private func serveArtist() {
      server.answer("getArtist") { _ in
        #"""
        "artist":{"id":"m","name":"Mora","album":[
          {"id":"old","name":"Old","year":2019},{"id":"new","name":"New","year":2026}]}
        """#
      }
      server.answer("getAlbum") { asked in
        let id = asked["id"] ?? ""
        return #""album":{"id":"\#(id)","name":"\#(id)","song":[{"id":"\#(id)-1","title":"One"}]}"#
      }
    }

    @Test func anArtistPlaysTheirTopSongs() async throws {
      serveArtist()
      server.answer("getTopSongs") { asked in
        #""topSongs":{"song":[{"id":"top \#(asked["artist"] ?? "")","title":"Top"}]}"#
      }
      let songs = try await library.songs(of: .named("Mora", id: "m"))
      #expect(songs.map(\.id) == ["top Mora"])
      #expect(server.requests(to: "getAlbum").isEmpty)
    }

    @Test func anArtistWithoutTopSongsPlaysTheirAlbumsFromTheNewest() async throws {
      serveArtist()
      server.refuse("getTopSongs")
      let songs = try await library.songs(of: .named("Mora", id: "m"))
      #expect(songs.map(\.id) == ["new-1", "old-1"])
    }

    @Test func whatIsKnownOfAnArtistIsThereWithoutConnection() async throws {
      server.answer("getArtistInfo2") { _ in
        #""artistInfo2":{"biography":"A singer.","similarArtist":[{"id":"f","name":"Feid"}]}"#
      }
      try await library.openArtistInfo("m") { _ in }
      server.goDown(true)
      var shown: ArtistInfo?
      await #expect(throws: (any Error).self) {
        try await restarted().openArtistInfo("m") { shown = $0 }
      }
      #expect(shown?.text == "A singer." && shown?.similar.map(\.id) == ["f"])
    }

    @Test func whatWasOpenedIsThereWithoutConnection() async throws {
      server.answer("getGenres") { _ in #""genres":{"genre":[{"value":"Rock"}]}"# }
      try await library.openGenres { _ in }
      server.goDown(true)
      var shown: [Genre] = []
      await #expect(throws: (any Error).self) {
        try await restarted().openGenres { shown = $0 }
      }
      #expect(shown.map(\.name) == ["Rock"])
    }

    @Test func someSectionsAreOnlyOfferedIfTheServerHasThem() async throws {
      server.answer("getIndexes") { _ in #""indexes":{"index":[]}"# }
      server.answer("getInternetRadioStations") { _ in #""internetRadioStations":{}"# }
      server.refuse("getPodcasts")
      #expect(library.sections.isEmpty)
      await library.openSections()
      #expect(library.sections == [.folders, .radio])
      server.goDown(true)
      let later = restarted()
      await later.openSections()
      #expect(later.sections == [.folders, .radio])
      server.goDown(false)
      server.refuse("getPodcasts", false)
      server.answer("getPodcasts") { _ in #""podcasts":{}"# }
      await later.openSections()
      #expect(later.sections == [.folders, .radio, .podcasts])
      #expect(server.requests(to: "getIndexes").count == 1)
    }

    // MARK: - Search

    private func serveSearch() {
      serve(albums: 0)
      server.answer("getArtists") { _ in #""artists":{}"# }
      server.answer("search3") { asked in
        if asked["query"] == "" {
          let song = #"{"id":"1","title":"Marea","artist":"Mora"}"#
          return #""searchResult3":{"song":[\#(asked["songOffset"] == "0" ? song : "")]}"#
        }
        return #""searchResult3":{"song":[{"id":"9","title":"Marea alta","artist":"Feid"}]}"#
      }
    }

    @Test func theServerAddsToWhatThePhoneFinds() async throws {
      serveSearch()
      await library.openCatalog()
      let search = Search(library)
      await search.look(for: " mar ")
      #expect(search.found.result.songs.map(\.id) == ["1", "9"])
      #expect(!search.isBusy)
      server.goDown(true)
      await search.look(for: "marea")
      #expect(search.found.result.songs.map(\.id) == ["1"])
      #expect(search.error != nil)
      await search.look(for: "")
      #expect(search.found.result.isEmpty && search.error == nil)
    }

    @Test func onlyTheLastWordsAreAskedToTheServer() async throws {
      serveSearch()
      let search = Search(library)
      let typing = Task { await search.look(for: "ma") }
      try await Task.sleep(for: .milliseconds(50))
      typing.cancel()
      await search.look(for: "marea")
      await typing.value
      #expect(server.requests(to: "search3").map { $0["query"] } == ["marea"])
      #expect(search.found.result.songs.map(\.id) == ["9"] && !search.isBusy)
    }
  }
}
