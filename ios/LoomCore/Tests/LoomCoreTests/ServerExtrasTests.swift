import Foundation
import Testing

@testable import LoomCore

struct ServerExtrasTests {
  private let server = MockServer()
  private let client: SubsonicClient

  init() throws { client = try server.client() }

  @Test func historyCopy() async throws {
    let play = PlayRecord(song: "1", title: "T", started: 5, listened: 9, done: true)
    server.answer(#"{"ok":true,"added":1,"next":3}"#)
    #expect(try await client.savePlays([play])?.next == 3)
    let sent = try server.takeRequest()
    #expect(sent.path == "/music/hub/api/history")
    #expect(sent.value("u") == "me")
    let page = try JSONDecoder().decode(PlayPage.self, from: Data(sent.body.utf8))
    #expect(page.plays == [play])
    // Servers without it say no, or show their web page.
    server.answer("nope", status: 404)
    #expect(try await client.savedPlays(after: 0) == nil)
    server.answer("<html></html>")
    #expect(try await client.savedPlays(after: 0) == nil)
  }

  @Test func coverSupportIsProbed() async throws {
    server.answer(#"{"ok":true}"#)
    server.answer("nope", status: 404)
    server.answer("<html></html>")
    for expected in [true, false, false] {
      #expect(try await client.canChangeCovers() == expected)
    }
  }

  @Test func joiningSongs() async throws {
    server.answer("a and b are needed", status: 400)
    server.answer("nope", status: 404)
    for expected in [true, false] {
      #expect(try await client.canMix() == expected)
      _ = try server.takeRequest()
    }
    server.answer(#"{"2":"mix","3":"tempo"}"#)
    let mixes = try await client.mixes(after: "1", next: ["2", "3"])
    #expect(mixes == ["2": SubsonicClient.mixes, "3": "tempo"])
    let request = try server.takeRequest()
    #expect(request.path == "/music/hub/api/automix/match")
    #expect(request.values("a") == ["1"] && request.values("b") == ["2", "3"])
    server.answer(#"{"state":"wait"}"#, status: 202)
    #expect(try await client.mix("1", into: "2") == nil)
    server.answer(
      #"{"state":"ready","leave":132.028662,"enter":24.1,"drop":24.0,"length":48.0,"glide":1.5,"lead":0.02322,"gainA":0.5,"gainB":0.6}"#
    )
    #expect(try await client.mix("1", into: "2")?.leave == 132.028662)
    server.answer(#"{"state":"no","why":"tempo"}"#, status: 409)
    let error = await #expect(throws: ServerError.self) { try await client.mix("1", into: "2") }
    #expect(error?.code == -409)
    // An older server that does not say everything is as good as none.
    server.answer(#"{"state":"ready","leave":1,"enter":2,"drop":1,"length":3}"#)
    await #expect(throws: ServerError.self) { try await client.mix("1", into: "2") }
  }

  // MARK: - Only in this app

  /// Navidrome answers what it does not know with its own web page, as if all went well.
  @Test func aWebPageIsNotAServerThatMixes() async throws {
    server.answer("<html></html>")
    #expect(try await !client.canMix())
    server.answer("{}")
    #expect(try await client.canMix())
  }

  @Test func aCoverIsSentAsAFile() async throws {
    server.answer("")
    try await client.setPlaylistCover("a/b", image: Data("picture".utf8))
    let sent = try server.takeRequest()
    #expect(sent.method == "POST")
    #expect(sent.path == "/music/hub/api/sonora/playlists/a%2Fb/cover")
    #expect(sent.body.contains("name=\"file\"; filename=\"cover\"\r\n"))
    #expect(sent.body.contains("\r\n\r\npicture\r\n--"))
    server.answer("")
    try await client.setPlaylistCover("a", image: nil)
    #expect(try server.takeRequest().method == "DELETE")
  }

  @Test func aJoinedPieceReplacesTheOneBefore() async throws {
    let file = FileManager.default.temporaryDirectory.appending(component: UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: file) }
    for piece in ["first", "second"] {
      server.answer(piece)
      try await client.mixAudio("1", into: "2", to: file)
      #expect(try String(contentsOf: file, encoding: .utf8) == piece)
    }
    server.answer("nope", status: 404)
    await #expect(throws: ServerError.self) { try await client.mixAudio("1", into: "2", to: file) }
    #expect(try String(contentsOf: file, encoding: .utf8) == "second")
  }
}
