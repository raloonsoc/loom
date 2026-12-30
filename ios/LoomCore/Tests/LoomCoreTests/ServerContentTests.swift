import Testing

@testable import LoomCore

/// What comes in shapes of its own: folders, radio, podcasts and lyrics.
struct ServerContentTests {
  private let server = MockServer()
  private let client: SubsonicClient

  init() throws { client = try server.client() }

  @Test func foldersHaveFoldersAndSongs() async throws {
    server.ok(
      #""indexes":{"index":[{"name":"A","artist":[{"id":1,"name":"ABBA"}]}],"child":[{"id":"9","title":"Loose","isDir":false}]}"#
    )
    let root = try await client.folderIndex()
    #expect(root.folders == [Folder(id: "1", name: "ABBA")])
    #expect(root.songs.map(\.title) == ["Loose"])
    server.ok(
      #"""
      "directory":{"id":"1","child":[{"id":"2","title":"Gold","isDir":true},
      {"id":"3","title":"SOS","isDir":false,"duration":200},
      {"id":"4","title":"Clip","isDir":false,"isVideo":true},{"id":"yt:5","title":"Else","isDir":false}]}
      """#)
    let inside = try await client.folder("1")
    #expect(inside.folders == [Folder(id: "2", name: "Gold")])
    #expect(inside.songs.map(\.title) == ["SOS"])
    _ = try server.takeRequest()
    let request = try server.takeRequest()
    #expect(request.path == "/music/rest/getMusicDirectory")
    #expect(request.value("id") == "1")
  }

  @Test func songsSayTheQualityOfTheirFile() async throws {
    server.ok(
      #"""
      "directory":{"id":"1","child":[
      {"id":"1","suffix":"flac","bitRate":2800,"bitDepth":24,"samplingRate":96000},
      {"id":"2","suffix":"mp3","bitRate":null}]}
      """#)
    let songs = try await client.folder("1").songs
    #expect(songs.map(\.bitRate) == [2_800, nil])
    #expect(songs.map(\.bitDepth) == [24, nil])
    #expect(songs.map(\.samplingRate) == [96_000, nil])
  }

  @Test func sectionsAreOnlyOfferedWhenTheServerHasThem() async throws {
    let answers: [LibrarySection: String] = [
      .folders: #""indexes":{"index":[]}"#, .radio: #""internetRadioStations":{}"#,
      .podcasts: #""podcasts":{}"#,
    ]
    #expect(LibrarySection.optional == Set(answers.keys))
    for (section, body) in answers {
      server.ok(body)
      server.refuse()
      server.answer("nope", status: 501)
      for expected in [true, false, false] {
        let found: Set = try await client.has(section) ? [section] : []
        #expect(LibrarySection.offered(found).contains(section) == expected)
      }
    }
    #expect(
      LibrarySection.offered([]) == LibrarySection.allCases.filter { answers[$0] == nil })
    #expect(LibrarySection.offered(Set(answers.keys)) == LibrarySection.allCases)
    #expect(LibrarySection.offered([]).last == .downloads)
  }

  @Test func stationsThatCannotBePlayedAreLeftOut() async throws {
    server.ok(
      #"""
      "internetRadioStations":{"internetRadioStation":[
      {"id":7,"name":"Jazz FM","streamUrl":" https://ice.example.com/jazz.pls ","homePageUrl":"https://jazz.example.com"},
      {"id":"b","name":"Broken","streamUrl":"rtsp://old.example.com/live"},{"id":"c","name":"Nothing"}]}
      """#)
    let stations = try await client.stations()
    #expect(stations.map(\.title) == ["Jazz FM"])
    #expect(stations.map(\.stream) == ["https://ice.example.com/jazz.pls"])
    #expect(stations[0].isLive)
    // A song could have the same id.
    #expect(stations[0].id != "7")
  }

  @Test func aStationIsNeverToldToTheServer() async throws {
    let station = Song(id: "station:1", title: "Jazz FM", stream: "https://ice.example.com/jazz")
    try await client.scrobble(station, time: 5, submission: false)
    try await client.scrobble(station, time: 5, submission: true)
    try await client.savePlayQueue(PlayQueue([station, Song(id: "1")]), position: 1500)
    #expect(server.requestCount == 0)

    server.ok(#""x":1"#)
    let queue = PlayQueue([Song(id: "1"), station, Song(id: "2")])
    try await client.savePlayQueue(queue, position: 1500)
    #expect(try server.takeRequest().values("id") == ["1", "2"])
    server.ok(#""x":1"#)
    try await client.scrobble(Song(id: "1"), time: 5, submission: true)
    #expect(try server.takeRequest().value("id") == "1")
  }

  @Test func episodesComeNewestFirstAndOnlyPlayOnceDownloaded() async throws {
    server.ok(
      #"""
      "podcasts":{"channel":[{"id":"ch","title":"Tech Talk","coverArt":"pc","episode":[
      {"id":"old","streamId":"so-old","title":"Episode 1","publishDate":"2026-11-01T08:00:00Z","status":"completed","duration":1800},
      {"id":"undated","title":"Trailer","status":"new"},
      {"id":"new","title":"Episode 2","publishDate":"2026-12-01T08:00:00Z","status":"downloading"},
      {"id":"skipped","streamId":"so-skipped","title":"Episode 0","publishDate":"2026-10-01T08:00:00Z","status":"skipped"}]}]}
      """#)
    let episodes = try await client.episodes(of: "ch")
    #expect(episodes.map(\.id) == ["new", "old", "skipped", "undated"])
    #expect(
      episodes.compactMap(\.song) == [
        Song(
          id: "so-old", title: "Episode 1", album: "Tech Talk", coverArt: "pc", duration: 1800,
          isEpisode: true)
      ])
    // It has a place in the queue of the server, but it is not music to learn from.
    #expect(episodes[1].song?.isLive == false && episodes[1].song?.isMusic == false)
    #expect(try server.takeRequest().value("id") == "ch")
  }

  @Test func showsHaveANameEvenWithoutATitle() async throws {
    server.ok(
      #""podcasts":{"channel":[{"id":"a","title":"Tech Talk","description":"Weekly."},{"id":"b","url":"https://feeds.example.com/b.xml"},{"id":"c"}]}"#
    )
    let titles = try await client.shows().map(\.title)
    #expect(titles == ["Tech Talk", "https://feeds.example.com/b.xml", "c"])
    #expect(try server.takeRequest().value("includeEpisodes") == "false")
  }

  @Test func theNewestEpisodesAreOptional() async throws {
    server.ok(
      #""newestPodcasts":{"episode":[{"id":"a","streamId":"so-a","channelId":"ch","title":"Episode 1","status":"completed"}]}"#
    )
    let episodes = try await client.newestEpisodes(count: 5)
    #expect(episodes.map(\.song?.id) == ["so-a"])
    // Here they come without their show, which the list of shows has.
    let shows = [
      Show(id: "other", title: "Other"), Show(id: "ch", title: "Tech Talk", coverArt: "pc"),
    ]
    let song = episodes[0].from(shows).song
    #expect([song?.album, song?.subtitle, song?.coverArt] == ["Tech Talk", "Tech Talk", "pc"])
    #expect(episodes[0].from([]) == episodes[0])
    server.refuse()
    #expect(try await client.newestEpisodes(count: 5).isEmpty)
  }

  @Test func lyricsPreferSynced() async throws {
    server.ok(
      #""lyricsList":{"structuredLyrics":[{"synced":false,"line":[{"value":"a"}]},{"synced":true,"line":[{"start":1000,"value":"one"},{"start":2500,"value":"two"}]}]}"#
    )
    let lyrics = try #require(try await client.lyrics(of: Song(id: "1")))
    #expect(lyrics.isSynced)
    #expect([0, 1000, 2499, 2500, 9000].map(lyrics.line) == [-1, 0, 0, 1, 1])
  }

  @Test func lyricsKnowWhenEachWordIsSung() async throws {
    server.ok(
      #"""
      "lyricsList":{"structuredLyrics":[{"kind":"translation","synced":true,"line":[{"start":0,"value":"no"}]},
      {"kind":"main","synced":true,"line":[{"start":1000,"value":" Qué niña"},{"start":4000,"value":"two"},{"start":5000,"value":"bad"}],
      "cueLine":[{"index":0,"start":1000,"value":" Qué niña","cue":[{"start":1000,"end":1500,"byteStart":1,"byteEnd":4,"value":"Qué"},{"start":2000,"end":3000,"byteStart":6,"byteEnd":10,"value":"niña"}]},
      {"index":2,"start":5000,"value":"bad","cue":[{"start":5000,"byteStart":0,"byteEnd":40,"value":"bad"}]}]}]}
      """#)
    let lyrics = try #require(try await client.lyrics(of: Song(id: "1")))
    #expect(lyrics.hasWords)
    let first = lyrics.lines[0]
    #expect(first.text == "Qué niña")
    let words = first.words.map { String(first.text.dropFirst($0.from).prefix($0.to - $0.from)) }
    #expect(words == ["Qué", "niña"])
    let sweep = Sweep(first, widths: first.text.map { _ in 1 })
    #expect([0, 1000, 9000].map(sweep.at) == [0, 0, 8])
    #expect(lyrics.lines.dropFirst().flatMap(\.words).isEmpty)
    #expect(try server.takeRequest().value("enhanced") == "true")
  }

  @Test func lyricsFallBackToPlainText() async throws {
    server.ok(#""lyricsList":{}"#)
    server.ok(#""lyrics":{"value":"[00:01.50]one\n[00:03]two"}"#)
    let lyrics = try await client.lyrics(of: Song(id: "1"))
    #expect(lyrics?.lines.map(\.start) == [1500, 3000])
    #expect(lyrics?.lines.map(\.text) == ["one", "two"])
  }
}
