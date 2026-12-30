import Testing

@testable import LoomCore

struct SearchTests {
  private static let songs = [
    song("lindor", "LINDOR", "Mora", "MICRODOSIS"),
    song("ia", "IA", "Clarent", "IA - Single", all: "Clarent, Mora"),
    song("diablo", "Diablo", "Rosalía", "MOTOMAMI"),
    song("despecha", "Despechá", "ROSALÍA", "MOTOMAMI +"),
    song("sumisa", "SUMISA", "Lucho RK", "SORDO DE UN PIE"),
    song(
      "bzrp", "Quevedo: Bzrp Music Sessions, Vol. 52", "Bizarrap", "Single",
      all: "Bizarrap & Quevedo"),
    song("gente", "Mi Gente", "J Balvin", "Vibras", all: "J Balvin, Willy William"),
    song("ddu", "Ddu-Du Ddu-Du", "BLACKPINK", "Square Up"),
    song("cant", "Can’t Stop", "Red Hot Chili Peppers", "By the Way"),
    song("asap", "Praise the Lord", "A$AP Rocky", "Testing"),
    song("mia", "Paper Planes", "M.I.A.", "Kala"),
    song("nina", "Niña", "Morat", "Balas Perdidas"),
    song("remix", "Relación (Remix) [feat. ROSALÍA & Farruko]", "Sech", "1 of 1"),
    song("diana", "Diana", "Paul Anka", "Oldies"),
  ]
  private let index = songIndex(songs)

  private static func song(
    _ id: String, _ title: String, _ artist: String, _ album: String = "", all: String? = nil
  ) -> Song {
    Song(id: id, title: title, artist: artist, album: album, displayArtist: all)
  }

  private func first(_ query: String) -> String? { index.find(query).first?.item.id }
  private func all(_ query: String) -> Set<String> { Set(index.find(query).map(\.item.id)) }

  @Test func titleAndArtistInAnyOrder() {
    for query in [
      "IA mora", "mora ia", "ia clarent", "clarent mora ia", "ia - mora", "IA de Mora",
      "ia clarent y mora", "ia ft. mora", " ia  mor",
    ] {
      #expect(first(query) == "ia", "\(query)")
    }
    #expect(all("ia mora") == ["ia"])
    #expect(first("lucho sumisa") == "sumisa")
    #expect(first("rk sordo") == "sumisa")
  }

  @Test func exactTitlesComeFirst() {
    #expect(first("ia") == "ia")
    #expect(all("mora") == ["lindor", "ia", "nina"])
    #expect(index.find("mora").last?.item.id == "nina")
  }

  @Test func accentsCapitalsAndSymbols() {
    for (query, id) in [
      ("despecha rosalia", "despecha"), ("DESPECHÁ", "despecha"), ("nina", "nina"),
      ("niña morat", "nina"), ("cant stop", "cant"), ("can't stop", "cant"),
      ("asap rocky", "asap"), ("a$ap", "asap"), ("mia paper", "mia"), ("m.i.a.", "mia"),
      ("ddu du", "ddu"), ("relacion rosalia", "remix"), ("quevedo 52", "bzrp"),
      ("bizarrap vol 52", "bzrp"),
    ] {
      #expect(first(query) == id, "\(query)")
    }
  }

  @Test func wordsWrittenTogetherOrApart() {
    #expect(first("migente") == "gente")
    #expect(first("black pink") == "ddu")
    #expect(first("dududdu") == "ddu")
  }

  @Test func slipsOnlyWhenNothingElseIsFound() {
    #expect(first("despcha") == "despecha")
    #expect(first("ia claretn") == "ia")
    #expect(first("bizzarap quevedo") == "bzrp")
    #expect(first("diabol rosalia") == "diablo")
    #expect(all("diana") == ["diana"])
    #expect(all("zzzz").isEmpty && all("ia rosalia xyz").isEmpty && all("  -  ").isEmpty)
    #expect(!isAlike("mora", "ia") && !isAlike("ia", "io"))
  }

  @Test func catalogKeepsWhatTheServerAddsButNotRepeated() {
    let mora = Artist(id: "m", name: "Mora")
    let songs = Self.songs
    let catalog = Catalog(
      songs: songs, albums: [Album(id: "a", name: "IA - Single", artist: "Clarent")],
      artists: [mora])
    let found = CatalogIndex(catalog).find("ia mora")
    #expect(found.songsFirst)
    let more = SearchResult(songs: [Self.song("2", "AURORA", "Mora"), songs[1]])
    #expect(found.adding(more).result.songs.map(\.id) == ["ia", "2"])
    let inside = CatalogIndex(Catalog(songs: songs))
    let server = SearchResult(songs: [songs[2], Self.song("new", "IA 2", "Mora")])
    #expect(inside.add(server, to: inside.find("ia")).result.songs.map(\.id) == ["ia", "new"])
    #expect(
      inside.add(server, to: inside.find("qqqq")).result.songs.map(\.id) == ["diablo", "new"])
    #expect(!CatalogIndex(Catalog(songs: songs, artists: [mora])).find("mora").songsFirst)
  }

  @Test func theBestResultIsTheOneThatFitsMost() {
    let nora = Artist(id: "n", name: "Nora Lind")
    let orchard = Album(id: "o", name: "Orchard", artist: "Nora Lind")
    let salt = Self.song("s", "Salt", "Nora Lind", "Orchard")
    let all = SearchResult(artists: [nora], albums: [orchard], songs: [salt])
    for (query, top) in [
      ("nora lind", Top.artist(nora)), ("orchard", .album(orchard)), ("salt", .song(salt)),
      ("nora orchard", .album(orchard)), ("salt nora", .song(salt)), ("slat", .song(salt)),
    ] {
      #expect(all.top(for: query) == top, "\(query)")
    }
    // Whoever has just that name goes before what is called like them.
    let named = SearchResult(
      artists: [nora], albums: [Album(id: "a", name: "Nora Lind", artist: "Nora Lind")],
      songs: [Self.song("t", "Nora Lind", "Nora Lind")])
    #expect(named.top(for: "nora lind") == .artist(nora))
    // The server may find things by something that is not shown.
    #expect(all.top(for: "zzzz") == nil)
    #expect(SearchResult().top(for: "salt") == nil)
  }

  @Test func aSingleIsFoundByItsNameAlone() {
    let single = Album(id: "i", name: "IA - Single", artist: "Clarent")
    let mix = Album(id: "j", name: "IA Mix", artist: "Clarent")
    #expect(SearchResult(albums: [mix, single]).top(for: "ia") == .album(single))
  }

  @Test func everyAlbumOfAnArtistIsFound() {
    let albums = (0..<40).map { Album(id: "\($0)", name: "Volume \($0)", artist: "Mora") }
    #expect(CatalogIndex(Catalog(albums: albums)).find("mora").result.albums.count == 40)
  }

  @Test func staysFastWithALargeLibrary() {
    let many = songIndex(
      (0..<20_000).map { i in
        var song = Self.songs[i % Self.songs.count]
        song.id = "\(i)"
        return song
      })
    _ = many.find("ia mora")
    let time = ContinuousClock().measure { _ = many.find("bizzarap quevedo") }
    #expect(time < .milliseconds(1500))
  }

  @Test func wordsAreTheOnesOfTheAndroidApp() {
    #expect(words("A$AP Rocky, Beyoncé") == ["asap", "rocky", "beyonce"])
    #expect(words("M.I.A & R.E.M. x N.W.A.") == ["mia", "rem", "x", "nwa"])
    #expect(
      words("Sr. X vol.2 Straße Øl Łódź Æon") == [
        "sr", "x", "vol", "2", "strasse", "ol", "lodz", "aeon",
      ])
    #expect(words("Rock ’n’ Roll ½ ２０") == ["rock", "n", "roll", "1", "2", "20"])
  }
}
