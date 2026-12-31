import Foundation
import Testing

@testable import LoomCore

struct ArtistTests {
  private let server = MockServer()
  private let client: SubsonicClient

  init() throws { client = try server.client() }

  private func album(_ id: String, _ year: Int?, cover: String? = nil) -> Album {
    var album = Album.named(id, id: id)
    album.year = year
    album.coverArt = cover
    return album
  }

  // MARK: - What the server says about them

  @Test func onlySimilarArtistsOfTheLibraryAreShown() async throws {
    server.ok(
      #""artistInfo2":{"biography":"A band.","similarArtist":[{"id":"","name":"Ghost"},{"id":"ytart:1","name":"Out"},{"name":"Nobody"},{"id":"b","name":"Ben","coverArt":"ar-b"}]}"#
    )
    let info = try await client.artistInfo("a")
    #expect(info.text == "A band.")
    #expect(info.similar.map(\.name) == ["Ben"])
    #expect(info.similar.map(\.coverArt) == ["ar-b"])
    let request = try server.takeRequest()
    #expect(request.path == "/music/rest/getArtistInfo2")
    #expect(request.value("id") == "a")
  }

  @Test func aServerThatKnowsNothingOfAnArtistIsNotAnError() async throws {
    server.ok(#""artistInfo2":{"biography":"  ","smallImageUrl":""}"#)
    #expect(try await client.artistInfo("a") == ArtistInfo())
    server.answer("nope", status: 404)
    #expect(try await client.artistInfo("a") == ArtistInfo())
    server.answer("nope", status: 404)
    #expect(try await client.mix(ofArtist: "a", count: 50).isEmpty)
  }

  @Test func aMixOnlyHasSongsOfTheLibrary() async throws {
    server.ok(#""similarSongs2":{"song":[{"id":"yt:1"},{"id":"in","title":"In"}]}"#)
    #expect(try await client.mix(ofArtist: "a", count: 50).map(\.id) == ["in"])
    let request = try server.takeRequest()
    #expect(request.path == "/music/rest/getSimilarSongs2")
    #expect(request.value("id") == "a")
    #expect(request.value("count") == "50")
  }

  @Test(arguments: [
    (
      "A singer. <a target='_blank' href=\"https://www.last.fm/music/X\">Read more on Last.fm</a>",
      "A singer."
    ),
    ("Rock &amp; roll &#8211; caf&eacute; &#x2764;", "Rock & roll – café ❤"),
    ("One<br/>two\n\n three", "One two three"),
    ("AT&T; 3 & 4 &unknown; &", "AT&T; 3 & 4 &unknown; &"),
    ("<a href='x'>Read more on Last.fm</a>", ""),
  ])
  func theTextHasNoTraceOfTheWeb(html: String, text: String) {
    #expect(plainText(html) == text)
  }

  // MARK: - Their page

  @Test func theNewestReleasesComeFirstAndThoseWithoutYearLast() {
    var artist = Artist.named("Ana", id: "a")
    artist.albums = [
      album("old", 1999), album("unknown", nil), album("new", 2026), album("same", 1999),
      album("zero", 0),
    ]
    #expect(artist.newestFirst.map(\.id) == ["new", "old", "same", "unknown", "zero"])
  }

  @Test func anArtistWithoutPhotoHasTheCoverOfTheirNewestAlbum() {
    var artist = Artist.named("Ana", id: "a")
    #expect(artist.picture == nil)
    artist.albums = [album("old", 1999, cover: "al-old"), album("bare", 2026)]
    #expect(artist.picture == "al-old")
    artist.albums.append(album("new", 2020, cover: "al-new"))
    #expect(artist.picture == "al-new")
    artist.coverArt = "ar-a"
    #expect(artist.picture == "ar-a")
  }

  @Test(arguments: [
    (["Album"], Release.album), ([], .album), (["Single"], .single), (["EP"], .ep),
    (["EP", "Live"], .ep), (["Album", "single"], .single),
  ])
  func aReleaseIsWhatTheServerCallsIt(types: [String], release: Release) {
    var album = Album.named("x", id: "x")
    album.releaseTypes = types
    #expect(album.release == release)
    #expect(album.isShort == (release != .album))
  }
}
