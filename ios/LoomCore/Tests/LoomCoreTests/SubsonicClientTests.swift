import Foundation
import Testing

@testable import LoomCore

struct SubsonicClientTests {
  private let server = MockServer()
  private let client: SubsonicClient

  init() throws { client = try server.client() }

  @Test func nullListsAreEmpty() async throws {
    server.ok(
      #""searchResult3":{"artist":null,"album":null,"song":[{"id":"1","title":"T","album":"Singles","duration":null}]}"#
    )
    let result = try await client.search("x y")
    #expect(result.artists.isEmpty)
    #expect(result.songs.map(\.album) == ["Singles"])
    let request = try server.takeRequest()
    #expect(request.path == "/music/rest/search3")
    #expect(request.value("query") == "x y")
    #expect(request.value("p") == nil)
  }

  @Test func givingUpIsNotAnError() async throws {
    server.answer("{}", after: 5)
    let search = Task { try await client.search("abc") }
    while server.requestCount == 0 { try await Task.sleep(for: .milliseconds(5)) }
    search.cancel()
    await #expect(throws: CancellationError.self) { try await search.value }
  }

  private let mixed =
    #"[{"id":"yt:1","title":"Out"},{"id":"in","title":"In","albumId":"ytalb:1","artistId":"ytart:1"}]"#

  @Test func onlyTheLibraryIsShown() async throws {
    let found =
      #""artist":[{"id":"ytart:1"},{"id":"a"}],"album":[{"id":"ytalb:1"},{"id":"b"}],"song":\#(mixed)"#
    server.ok(#""searchResult3":{\#(found)}"#)
    server.ok(#""starred2":{\#(found)}"#)
    for result in [try await client.search("x"), try await client.starred()] {
      #expect(result.artists.map(\.id) == ["a"])
      #expect(result.albums.map(\.id) == ["b"])
      #expect(result.songs.map(\.id) == ["in"])
      #expect(result.songs[0].albumPage == nil && result.songs[0].artistPage == nil)
    }
    server.ok(#""album":{"id":"b","song":\#(mixed)}"#)
    #expect(try await client.album("b").songs.map(\.id) == ["in"])
    server.ok(#""artist":{"id":"a","album":[{"id":"ytalb:1"},{"id":"b"}]}"#)
    #expect(try await client.artist("a").albums.map(\.id) == ["b"])
    server.ok(#""topSongs":{"song":\#(mixed)}"#)
    #expect(try await client.topSongs(of: "Ana", count: 5).map(\.id) == ["in"])
    server.ok(#""playlist":{"id":"p","entry":\#(mixed)}"#)
    #expect(try await client.playlist("p").songs.map(\.id) == ["in"])
    server.answer("nope", status: 404)
    #expect(try await client.topSongs(of: "Ana", count: 5).isEmpty)
  }

  @Test func aSavedQueueLosesItsPlaceWithItsSong() async throws {
    server.ok(#""playQueue":{"current":"yt:1","position":9000,"entry":\#(mixed)}"#)
    server.ok(#""playQueue":{"current":"in","position":9000,"entry":\#(mixed)}"#)
    for position in [0, 9000] {
      let queue = try #require(try await client.playQueue())
      #expect(queue.songs.map(\.id) == ["in"])
      #expect(queue.position == position)
    }
    server.ok(#""playQueue":{"current":"yt:1","entry":[{"id":"yt:1"}]}"#)
    #expect(try await client.playQueue() == nil)
  }

  @Test(arguments: [("a", 2, "4"), ("b", 1, "2"), ("a", 7, "1")])
  func theRightSongLeavesAPlaylist(song: String, index: Int, removed: String) async throws {
    server.ok(
      #""playlist":{"id":"p","entry":[{"id":"yt:1"},{"id":"a"},{"id":"b"},{"id":"yt:2"},{"id":"a"}]}"#
    )
    server.ok(#""x":1"#)
    try await client.remove(song, at: index, fromPlaylist: "p")
    _ = try server.takeRequest()
    #expect(try server.takeRequest().value("songIndexToRemove") == removed)
  }

  private func servePlaylist() {
    server.ok(
      #""playlist":{"id":"p","entry":[{"id":"yt:1"},{"id":"a"},{"id":"b"},{"id":"yt:2"},{"id":"a"},{"id":"c"}]}"#
    )
    server.ok(#""playlist":{"id":"p"}"#)
  }

  @Test(arguments: [
    (0, 3, ["yt:1", "b", "a", "yt:2", "c", "a"]), (3, 0, ["yt:1", "c", "a", "yt:2", "b", "a"]),
    (1, 2, ["yt:1", "a", "a", "yt:2", "b", "c"]),
  ])
  func aSongMovesAndWhatIsNotShownStaysInItsPlace(from: Int, to: Int, sent: [String]) async throws {
    servePlaylist()
    try await client.move(from, to: to, in: ["a", "b", "a", "c"], ofPlaylist: "p")
    _ = try server.takeRequest()
    let request = try server.takeRequest()
    #expect(request.path.hasSuffix("/createPlaylist"))
    #expect(request.value("playlistId") == "p" && request.value("name") == nil)
    #expect(request.values("songId") == sent)
  }

  @Test(arguments: [["a", "b", "c"], ["a", "b", "a", "c", "d"], ["b", "a", "a", "c"]])
  func nothingMovesInAPlaylistThatIsNoLongerLikeThat(seen: [String]) async throws {
    servePlaylist()
    await #expect(throws: ServerError.self) {
      try await client.move(0, to: 1, in: seen, ofPlaylist: "p")
    }
    #expect(server.requestCount == 1)
  }

  @Test func theWholeLibraryIsReadPastWhatIsLeftOut() async throws {
    server.ok(#""searchResult3":{"song":\#(mixed)}"#)
    server.ok(#""searchResult3":{"song":[{"id":"last"}]}"#)
    #expect(try await client.allSongs(most: 100, page: 2).map(\.id) == ["in", "last"])
    let offsets = [try server.takeRequest(), try server.takeRequest()].map {
      $0.value("songOffset")
    }
    #expect(offsets == ["0", "2"])
  }

  @Test func artistsKeepTheLettersOfTheServer() async throws {
    server.ok(
      #""artists":{"index":[{"name":"B","artist":[{"id":"1","name":"The Beatles"}]},{"name":"Y","artist":[{"id":"yt:2"}]}]}"#
    )
    let groups = try await client.artistGroups()
    #expect(groups.map(\.name) == ["B"])
    #expect(groups.flatMap(\.artists).map(\.name) == ["The Beatles"])
  }

  @Test func everyAlbumIsReadPastWhatIsLeftOut() async throws {
    server.ok(#""albumList2":{"album":\#(mixed)}"#)
    server.ok(#""albumList2":{"album":[{"id":"last"}]}"#)
    #expect(try await client.allAlbums(page: 2).map(\.id) == ["in", "last"])
    let asked = [try server.takeRequest(), try server.takeRequest()]
    #expect(asked.map { $0.value("offset") } == ["0", "2"])
    #expect(asked.allSatisfy { $0.value("type") == "alphabeticalByName" })
  }

  @Test func aSplitAlbumHasTheSongsOfAllItsParts() async throws {
    server.ok(#""album":{"id":"a","name":"X","artist":"Mora","song":[{"id":"1","track":1}]}"#)
    server.ok(
      #""album":{"id":"b","name":"X","artist":"Mora, Feid","song":[{"id":"2","track":2}]}"#)
    let album = try await client.album("a", parts: ["b", "a"])
    #expect(album.songs.map(\.id) == ["1", "2"])
    #expect(server.requestCount == 2)
  }

  @Test func aPartThatIsGoneIsLeftOut() async throws {
    server.ok(#""album":{"id":"a","name":"X","song":[{"id":"1"}]}"#)
    server.refuse()
    #expect(try await client.album("a", parts: ["a", "b"]).songs.map(\.id) == ["1"])
  }

  @Test func nothingElseIsAskedFor() {
    let parts = URLComponents(url: client.streamURL("1"), resolvingAgainstBaseURL: false)
    let names = Set(parts?.queryItems?.map(\.name) ?? [])
    #expect(names.subtracting(["u", "t", "s", "v", "c"]) == ["id"])
  }

  @Test func convertedSongsSayHow() {
    let parts = URLComponents(url: client.streamURL("1", kbps: 128), resolvingAgainstBaseURL: false)
    let asked = Dictionary(
      parts?.queryItems?.map { ($0.name, $0.value) } ?? [], uniquingKeysWith: { $1 })
    #expect(asked["id"] == "1" && asked["format"] == "opus" && asked["maxBitRate"] == "128")
  }

  @Test func someServersConvertFromAnySecond() async throws {
    server.ok(#""openSubsonicExtensions":[{"name":"transcodeOffset","versions":[1]}]"#)
    server.ok(#""openSubsonicExtensions":[{"name":"songLyrics","versions":[1]}]"#)
    server.refuse()
    for expected in [true, false, false] {
      #expect(try await client.canStartAnywhere() == expected)
    }
  }

  @Test func serverErrorsKeepTheirMessage() async throws {
    server.answer(
      #"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"Wrong username or password"}}}"#
    )
    let error = await #expect(throws: ServerError.self) { try await client.ping() }
    #expect(error?.isBadLogin == true)
    #expect(error?.localizedDescription == "Wrong username or password")
    server.answer("<html>hello</html>")
    await #expect(throws: ServerError.self) { try await client.ping() }
    server.answer("oops", status: 502)
    await #expect(throws: ServerError.self) { try await client.ping() }
  }

  @Test func longListsGoInTheBody() async throws {
    server.ok(#""x":1"#)
    let songs = (1...500).map { Song(id: "id\($0)") }
    try await client.savePlayQueue(PlayQueue(songs, start: 2), position: 1500)
    let request = try server.takeRequest()
    #expect(request.method == "POST")
    #expect(request.body.contains("id=id500") && request.body.contains("current=id3"))
    #expect(request.url.query() == nil)
  }

  @Test func albumPagesGoOnFromWhatTheServerCounted() async throws {
    server.ok(#""albumList2":{"album":[{"id":"1"},{"id":"ytalb:2"}]}"#)
    let page = try await client.albumPage(.sorted(.added), size: 2, offset: 4)
    #expect(page.albums.map(\.id) == ["1"])
    #expect(page.next == 6)
    let request = try server.takeRequest()
    #expect(request.value("type") == "newest")
    #expect(request.value("offset") == "4")
    server.ok(#""albumList2":{"album":[{"id":"3"}]}"#)
    #expect(try await client.albumPage(.sorted(.added), size: 2, offset: 6).next == nil)
  }

  @Test func albumsOfAGenreOrADecade() async throws {
    server.ok(#""albumList2":{}"#)
    server.ok(#""albumList2":{}"#)
    _ = try await client.albumPage(.genre("R&B"), size: 5)
    _ = try await client.albumPage(.decade(1990), size: 5)
    let (genre, decade) = (try server.takeRequest(), try server.takeRequest())
    #expect(["type", "genre"].map(genre.value) == ["byGenre", "R&B"])
    #expect(["type", "fromYear", "toYear"].map(decade.value) == ["byYear", "1990", "1999"])
  }

  @Test func genresWithoutANameAreLeftOut() async throws {
    server.ok(
      #""genres":{"genre":[{"value":"K-Pop","albumCount":3,"songCount":9},{"value":""}]}"#)
    #expect(try await client.genres() == [Genre(name: "K-Pop", albumCount: 3, songCount: 9)])
  }

  @Test func aQueueFromTheDesktopIsFromAnotherApp() async throws {
    func isFromAnotherApp(_ by: String?) async throws -> Bool {
      let changedBy = by.map { #""changedBy":"\#($0)","# } ?? ""
      server.ok(#""playQueue":{"current":"1",\#(changedBy)"entry":[{"id":"1"}]}"#)
      return try #require(try await client.playQueue()).isFromAnotherApp
    }
    #expect(try await isFromAnotherApp("loom"))
    let own = try server.takeRequest().value("c")
    #expect(try await !isFromAnotherApp(own))
    #expect(try await !isFromAnotherApp(nil))
  }

  @Test(arguments: [
    (" 10.0.0.2:4533/ ", "http://10.0.0.2:4533/"),
    ("https://a.example/music/rest", "https://a.example/music/"), (" ", nil), ("http://", nil),
  ])
  func addresses(typed: String, address: String?) {
    #expect(ServerAddress(typed)?.url.absoluteString == address)
  }

  // MARK: - Only in this app

  @Test func signsWhatItAsksForWithoutThePassword() throws {
    let parts = URLComponents(url: client.streamURL("1"), resolvingAgainstBaseURL: false)
    let items = Dictionary(
      uniqueKeysWithValues: parts?.queryItems?.map { ($0.name, $0.value) } ?? [])
    let salt = try #require(items["s"] ?? nil)
    #expect(items["t"] == md5("secret" + salt))
    #expect(md5("sesamec19b2d") == "26719a1196d2a940705a59634eb18eab")
  }

  @Test func symbolsReachTheServerAsTheyAre() async throws {
    server.ok(#""searchResult3":{}"#)
    _ = try await client.search("a+b & c=d/é?")
    let request = try server.takeRequest()
    #expect(request.value("query") == "a+b & c=d/é?")
    // Servers read a "+" in an address as a space.
    #expect(request.url.absoluteString.contains("query=a%2Bb%20%26%20c%3Dd%2F%C3%A9%3F"))
  }

  @Test func nothingSaysTheToken() async throws {
    let token = try #require(client.login.first { $0.0 == "t" }).1
    server.fail(.cannotConnectToHost)
    let error = await #expect(throws: URLError.self) { try await client.ping() }
    #expect(error?.code == .cannotConnectToHost)
    var dumped = ""
    dump(client, to: &dumped)
    let said = "\(String(describing: error)) \(String(reflecting: error)) \(error?.userInfo ?? [:])"
    for text in [said, "\(client)", String(reflecting: client), dumped] {
      #expect(!text.contains(token))
    }
  }

  @Test func aBrokenConnectionIsTriedAgainOnce() async throws {
    server.fail(.networkConnectionLost)
    server.ok(#""x":1"#)
    try await client.ping()
    #expect(server.requestCount == 2)
    for _ in 0..<2 { server.fail(.networkConnectionLost) }
    await #expect(throws: URLError.self) { try await client.ping() }
    #expect(server.requestCount == 4)
    // What changes something could be done twice.
    server.fail(.networkConnectionLost)
    let songs = (1...50).map { Song(id: "\($0)") }
    await #expect(throws: URLError.self) {
      try await client.savePlayQueue(PlayQueue(songs), position: 0)
    }
    #expect(server.requestCount == 5)
  }
}
