import Testing

@testable import LoomCore

struct AlbumsTests {
  private static func album(
    _ id: String, _ artist: String, _ name: String = "ESTRELLA", year: Int? = 2024, count: Int = 1
  ) -> Album {
    Album(
      id: id, name: name, artist: artist, songCount: count, duration: count * 100, year: year)
  }

  private let split = [
    album("1", "Mora & Yandel"), album("2", "Mora & Arcángel"), album("x", "Kaowin", "Estrella"),
    album("3", "Mora", count: 8), album("4", "Mora & RaiNao", year: nil),
  ]

  @Test func onePerAlbumWhoeverSingsInIt() {
    let joined = split.joined
    #expect(joined.map(\.id) == ["3", "x"])
    #expect(joined[0].parts == ["3", "1", "2", "4"])
    #expect(joined[0].artist == "Mora")
    #expect(joined[0].songCount == 11)
    #expect(Array(split.reversed()).joined.first?.id == "3")
    #expect(joined.joined == joined)
  }

  @Test func aSplitAlbumWasPlayedWhenItsLastPartWas() throws {
    var (a, b) = (split[0], split[1])
    a.played = "2026-01-02T00:00:00Z"
    a.userRating = 2
    b.played = "2026-03-04T00:00:00Z"
    b.originalReleaseDate = ItemDate(year: 2024)
    let joined = [a, b].joined
    let whole = try #require(joined.first)
    #expect(joined.count == 1)
    #expect(whole.played == "2026-03-04T00:00:00Z")
    #expect(whole.userRating == 2)
    #expect(whole.originalReleaseDate == ItemDate(year: 2024))
  }

  @Test func decadesFromTheLastToTheFirst() {
    let years = [1999, 2020, nil, 2000, 0, 2029, 1990]
    let albums = years.enumerated().map { Self.album("\($0.offset)", "A", year: $0.element) }
    #expect(
      albums.decades == [
        DecadeCount(first: 2020, albums: 2), DecadeCount(first: 2000, albums: 1),
        DecadeCount(first: 1990, albums: 2),
      ])
  }

  @Test func namedAfterTheArtistTheyShare() {
    #expect(Array(split.prefix(2)).joined.map(\.artist) == ["Mora"])
    let comma = [
      Self.album("1", "Tyler, The Creator & A"), Self.album("2", "Tyler, The Creator & B"),
    ]
    #expect(comma.joined.map(\.artist) == ["Tyler, The Creator"])
  }

  @Test func differentAlbumsStayApart() {
    func apart(_ albums: Album...) { #expect(albums.joined == albums) }
    apart(
      Self.album("1", "Weezer", "Weezer", year: 1994),
      Self.album("2", "Weezer", "Weezer", year: 2001))
    apart(Self.album("1", "Mora"), Self.album("2", "Mora"))
    apart(Self.album("1", "Mora"), Self.album("2", "Mora & Yandel", year: 2020))
    apart(Self.album("1", "Mora"), Self.album("2", "Kaowin"))
    apart(Self.album("1", ""), Self.album("2", ""))
    var (long, short) = (Self.album("1", "Mora"), Self.album("2", "Mora & Yandel"))
    long.releaseTypes = ["Album"]
    short.releaseTypes = ["Single"]
    apart(long, short)
  }

  @Test func songsOfEveryPartInOrderAndOnce() {
    func page(_ id: String, _ artist: String, _ songs: (String, Int)...) -> Album {
      var album = Self.album(id, artist)
      album.songs = songs.map { Song(id: $0.0, title: $0.0, track: $0.1) }
      return album
    }
    let one = page("1", "Mora", ("a", 1), ("c", 3))
    let two = page("2", "Mora & Yandel", ("b", 2), ("c", 3))
    let three = page("3", "Mora & SAIKO", ("d", 4))
    #expect(wholeAlbum([three, one, two]).songs.map(\.id) == ["a", "b", "c", "d"])
    #expect(wholeAlbum([one]) == one)
  }

  @Test func foundByAnyoneInIt() {
    let index = CatalogIndex(Catalog(albums: split))
    for query in ["estrella mora", "estrella yandel", "rainao"] {
      #expect(index.find(query).result.albums.first?.id == "3", "\(query)")
    }
    #expect(index.find("estrella").result.albums.count == 2)
    #expect(Set(index.parts.keys) == ["1", "2", "3", "4"])
    let more = SearchResult(albums: split)
    #expect(index.add(more, to: index.find("estrella")).result.albums.count == 2)
    #expect(Found().adding(more).result.albums.count == 2)
  }

  @Test func everyListOfAlbumsIsKeptUnderItsOwnName() {
    let genres = ["R&B", "R/B", "발라드", "트로트", "1990"].map(AlbumSource.genre)
    let keys = (AlbumList.allCases.map(AlbumSource.sorted) + genres + [.decade(1990)]).map(\.key)
    #expect(Set(keys).count == keys.count)
    #expect(keys.allSatisfy { $0.wholeMatch(of: /[A-Za-z0-9_-]{1,100}/) != nil })
  }
}
