import Foundation
import LoomCore
import Synchronization
import Testing
import UIKit

@testable import Loom

extension AppTests {
  @MainActor
  final class PlaylistsTests {
    /// The songs of the only playlist of the server.
    private nonisolated final class Shelf: Sendable {
      let songs = Mutex(["a", "b", "c", "d"])
      let name = Mutex<String?>("Mix")
    }

    private let server: SampleServer
    private let client: SubsonicClient
    private let shelf = Shelf()
    private let folder = URL.temporaryDirectory.appending(component: UUID().uuidString)
    private let files: AccountFiles
    private let playlists: Playlists

    init() async throws {
      server = try SampleServer()
      let port = try await server.start().port ?? 0
      let address = try #require(ServerAddress("127.0.0.1:\(port)"))
      client = SubsonicClient(server: address, user: "me", password: "secret")
      files = AccountFiles(UUID(), in: folder)
      playlists = Playlists(client, files)
      serve()
    }

    deinit {
      server.stop()
      try? FileManager.default.removeItem(at: folder)
    }

    private func serve() {
      let shelf = shelf
      server.answer("getPlaylists") { _ in
        let lists = shelf.name.withLock { $0.map { #"{"id":"p","name":"\#($0)"}"# } }
        return #""playlists":{"playlist":[\#(lists ?? "")]}"#
      }
      server.answer("getPlaylist") { _ in
        let songs = shelf.songs.withLock { $0.map { #"{"id":"\#($0)","title":"\#($0)"}"# } }
        return #""playlist":{"id":"p","name":"Mix","entry":[\#(songs.joined(separator: ","))]}"#
      }
      server.answer("createPlaylist") { asked in
        let songs = asked["songId"]?.split(separator: ",").map(String.init) ?? []
        if asked["playlistId"] != nil { shelf.songs.withLock { $0 = songs } }
        return #""playlist":{"id":"p"}"#
      }
      server.answer("updatePlaylist") { asked in
        if let name = asked["name"] { shelf.name.withLock { $0 = name } }
        shelf.songs.withLock { songs in
          if let index = asked["songIndexToRemove"].flatMap(Int.init) { songs.remove(at: index) }
          songs += asked["songIdToAdd"]?.split(separator: ",").map(String.init) ?? []
        }
        return #""x":1"#
      }
      server.answer("deletePlaylist") { _ in
        shelf.name.withLock { $0 = nil }
        return #""x":1"#
      }
    }

    private var shown: String { playlists.opened["p"]?.songs.map(\.id).joined() ?? "" }
    private var onServer: String { shelf.songs.withLock { $0.joined() } }

    private func song(_ id: String) throws -> Song {
      try JSONDecoder().decode(Song.self, from: Data(#"{"id":"\#(id)"}"#.utf8))
    }

    // MARK: - The songs of one

    @Test func aMoveIsShownAtOnceAndReachesTheServer() async throws {
      try await playlists.open("p")
      let move = Task { try await playlists.move(0, to: 2, in: "p") }
      await Task.yield()
      #expect(shown == "bcad" && onServer == "abcd")
      try await move.value
      #expect(shown == "bcad" && onServer == "bcad")
    }

    @Test func aRefusedMoveGoesBack() async throws {
      try await playlists.open("p")
      server.refuse("createPlaylist")
      let move = Task { try await playlists.move(3, to: 0, in: "p") }
      await Task.yield()
      #expect(shown == "dabc")
      await #expect(throws: ServerError.self) { try await move.value }
      #expect(shown == "abcd" && onServer == "abcd")
    }

    @Test func withoutConnectionNothingLooksChanged() async throws {
      try await playlists.open("p")
      server.goDown(true)
      let first = try song("a")
      await #expect(throws: (any Error).self) { try await playlists.move(3, to: 0, in: "p") }
      await #expect(throws: (any Error).self) {
        try await playlists.remove(first, at: 0, from: "p")
      }
      #expect(shown == "abcd")
    }

    @Test func quickChangesEndUpInOrder() async throws {
      try await playlists.open("p")
      let first = Task { try await playlists.move(0, to: 3, in: "p") }
      await Task.yield()
      let second = Task { try await playlists.move(0, to: 1, in: "p") }
      await Task.yield()
      let third = Task { [self] in try await playlists.remove(try song("d"), at: 2, from: "p") }
      await Task.yield()
      #expect(shown == "cba")
      try await first.value
      #expect(shown == "cba")
      try await second.value
      try await third.value
      #expect(shown == "cba" && onServer == "cba")
    }

    @Test func aMoveNeverUndoesWhatAnotherDeviceDid() async throws {
      try await playlists.open("p")
      shelf.songs.withLock { $0 = ["a", "b", "c", "d", "new"] }
      await #expect(throws: ServerError.self) { try await playlists.move(0, to: 1, in: "p") }
      #expect(shown == "abcdnew" && onServer == "abcdnew")
    }

    @Test func songsAlreadyThereAreNotAddedTwice() async throws {
      try await playlists.open("p")
      let repeated = try await playlists.add([song("b"), song("e")], to: "p")
      #expect(repeated.map(\.id) == ["b"])
      #expect(shown == "abcde" && onServer == "abcde")
      try await playlists.add(all: repeated, to: "p")
      #expect(shown == "abcdeb" && onServer == "abcdeb")
    }

    @Test func theSongsAreThereWithoutConnection() async throws {
      try await playlists.open("p")
      server.goDown(true)
      let later = Playlists(client, files)
      #expect(try await later.songs(of: "p").map(\.id) == ["a", "b", "c", "d"])
    }

    // MARK: - All of them

    @Test func aRefusedNameOrDeletionLeavesThePlaylist() async throws {
      await playlists.open()
      server.refuse("updatePlaylist")
      server.refuse("deletePlaylist")
      await #expect(throws: ServerError.self) { try await playlists.rename("p", to: "Other") }
      await #expect(throws: ServerError.self) { try await playlists.delete("p") }
      #expect(playlists.all?.map(\.name) == ["Mix"])
      server.refuse("updatePlaylist", false)
      server.refuse("deletePlaylist", false)
      try await playlists.rename("p", to: "Other")
      #expect(playlists.all?.map(\.name) == ["Other"])
      try await playlists.delete("p")
      #expect(playlists.all?.isEmpty == true)
    }

    @Test func theOrderOfTheListsIsKept() async throws {
      server.answer("getPlaylists") { _ in
        #""playlists":{"playlist":[{"id":"1","name":"A"},{"id":"2","name":"B"}]}"#
      }
      await playlists.open()
      playlists.arrange(PlaylistOrder(sort: .custom, custom: ["2", "1"]))
      #expect(playlists.all?.map(\.id) == ["2", "1"])
      await playlists.open()
      let later = Playlists(client, files)
      await later.open()
      #expect(later.all?.map(\.id) == ["2", "1"])
    }

    // MARK: - Hearts

    private func serveStars() {
      server.answer("getStarred2") { _ in
        #""starred2":{"song":[{"id":"a"}],"album":[{"id":"1","name":"X","artist":"M"}]}"#
      }
      server.answer("star") { _ in #""x":1"# }
      server.answer("unstar") { _ in #""x":1"# }
    }

    @Test func aHeartIsShownAtOnceAndGoesBackIfRefused() async throws {
      serveStars()
      let library = Library(client, files)
      await library.openStars()
      server.refuse("star")
      let star = Task { try await library.setStarred("b", .song, true) }
      await Task.yield()
      #expect(library.starred == ["a", "1", "b"])
      await #expect(throws: ServerError.self) { try await star.value }
      #expect(library.starred == ["a", "1"])
      server.refuse("star", false)
      try await library.setStarred("b", .song, true)
      try await library.setStarred("a", .song, false)
      #expect(library.starred == ["1", "b"])
      #expect(server.requests(to: "unstar").map { $0["id"] } == ["a"])
      server.goDown(true)
      let later = Library(client, files)
      await later.openStars()
      #expect(later.starred == ["1", "b"])
    }

    @Test func twoRefusedTapsLeaveTheHeartAsTheServerHasIt() async throws {
      serveStars()
      let library = Library(client, files)
      await library.openStars()
      server.goDown(true)
      let on = Task { try? await library.setStarred("b", .song, true) }
      await Task.yield()
      let off = Task { try? await library.setStarred("b", .song, false) }
      await on.value
      await off.value
      #expect(library.starred == ["a", "1"])
    }

    // MARK: - Covers

    @Test func theCoverCanBeChosen() async throws {
      await playlists.open()
      #expect(!playlists.canChangeCovers)
      server.acceptCovers()
      await playlists.open()
      #expect(playlists.canChangeCovers)
      let picture = UIGraphicsImageRenderer(size: CGSize(width: 900, height: 600)).pngData {
        UIColor.red.setFill()
        $0.fill(CGRect(x: 0, y: 0, width: 900, height: 600))
      }
      try await playlists.setCover("p", picture)
      try await playlists.setCover("p", nil)
      #expect(server.covers == ["POST JPEG", "DELETE"])
      await #expect(throws: CoverPicture.Unreadable.self) {
        try await playlists.setCover("p", Data("text".utf8))
      }
    }

    @Test func largePicturesAreMadeSmaller() async throws {
      let format = UIGraphicsImageRendererFormat()
      format.scale = 1
      let size = CGSize(width: 2800, height: 1400)
      let picture = UIGraphicsImageRenderer(size: size, format: format).pngData { _ in }
      let small = try #require(UIImage(data: try await CoverPicture.jpeg(from: picture)))
      #expect(small.size == CGSize(width: 1400, height: 700))
    }

    // MARK: - Actions

    private func actions(_ playback: Playback) -> Actions {
      let library = Library(client, files)
      let downloads = Downloads(
        client, files, Transfers(.ephemeral, in: folder), Extras(library, Covers()),
        Settings(MemoryDefaults()), account: UUID(), in: folder)
      return Actions(
        playback, library, playlists, downloads, ForYou(library, Plays(client, files)))
    }

    @Test func addingToTheQueueCanBeUndone() async throws {
      let playback = Playback(Settings(MemoryDefaults()))
      let actions = actions(playback)
      playback.edit { [a = try song("a"), b = try song("b")] _ in PlayQueue([a, b]) }
      let before = playback.queue
      actions.addToQueue([try song("c")])
      #expect(playback.queue.upcoming.map(\.song.id) == ["c", "b"])
      let c = playback.queue
      playback.play([try song("d")])
      #expect(actions.message?.text == "Queue replaced")
      actions.message?.act()
      #expect(playback.queue == c)
      actions.playNext([try song("d")])
      actions.message?.act()
      #expect(playback.queue == c && playback.queue != before)
      playback.pause()
    }

    @Test func anArtistWithoutMixSaysSo() async throws {
      let playback = Playback(Settings(MemoryDefaults()))
      let actions = actions(playback)
      server.answer("getSimilarSongs2") { _ in #""similarSongs2":{}"# }
      await actions.startMix(of: .named("Mora", id: "m")).value
      #expect(actions.message?.text == "No mix is available for this artist")
      #expect(playback.queue.isEmpty)
      server.answer("getSimilarSongs2") { asked in
        #""similarSongs2":{"song":[{"id":"\#(asked["count"] ?? "")","title":"Like it"}]}"#
      }
      await actions.startMix(of: .named("Mora", id: "m")).value
      #expect(playback.queue.items.map(\.song.id) == ["50"])
      playback.pause()
    }

    private func serveLibrary(songs: Int) {
      server.answer("getAlbumList2") { _ in #""albumList2":{}"# }
      server.answer("getArtists") { _ in #""artists":{}"# }
      server.answer("search3") { asked in
        let from = Int(asked["songOffset"] ?? "") ?? 0
        let page = (from..<max(from, min(from + 500, songs))).map { #"{"id":"\#($0)"}"# }
        return #""searchResult3":{"song":[\#(page.joined(separator: ","))]}"#
      }
    }

    @Test func theWholeLibraryIsShuffled() async throws {
      let playback = Playback(Settings(MemoryDefaults()))
      let actions = actions(playback)
      serveLibrary(songs: 1200)
      await actions.shuffleLibrary(Connection()).value
      let songs = playback.queue.items.compactMap { Int($0.song.id) }
      #expect(songs.count == 500 && Set(songs).count == 500)
      // Also from the last page.
      #expect(songs.contains { $0 >= 1000 } && songs != songs.sorted())
      #expect(playback.queue.isShuffled && playback.queue.source == "Library")
      // It is read only once.
      let asked = server.requests(to: "search3").count
      await actions.shuffleLibrary(Connection()).value
      #expect(server.requests(to: "search3").count == asked)
      playback.pause()
    }

    @Test func aLibraryThatCannotBeShuffledSaysWhy() async throws {
      let playback = Playback(Settings(MemoryDefaults()))
      let actions = actions(playback)
      server.goDown(true)
      await actions.shuffleLibrary(Connection()).value
      #expect(actions.message?.text == "Couldn't read your library")
      server.goDown(false)
      serveLibrary(songs: 0)
      await actions.shuffleLibrary(Connection()).value
      #expect(actions.message?.text == "Your library is empty")
      #expect(playback.queue.isEmpty)
    }

    @Test func withoutConnectionOnlyWhatIsOnThePhoneIsShuffled() async throws {
      let playback = Playback(Settings(MemoryDefaults()))
      let actions = actions(playback)
      serveLibrary(songs: 3)
      await actions.shuffleLibrary(Connection(isOffline: true)).value
      #expect(actions.message?.text == "Nothing is downloaded to play offline")
      #expect(playback.queue.isEmpty)
    }

    @Test func aDeletedPlaylistClosesItsPage() async throws {
      let actions = actions(Playback(Settings(MemoryDefaults())))
      await playlists.open()
      let list = try #require(playlists.all?.first)
      actions.tab = .playlists
      actions.open(.playlist(list))
      server.refuse("deletePlaylist")
      actions.delete(list)
      let limit = ContinuousClock.now + .seconds(10)
      while actions.message == nil, .now < limit { try await Task.sleep(for: .milliseconds(5)) }
      #expect(actions.message?.text == "Not allowed" && actions.paths[.playlists]?.count == 1)
      server.refuse("deletePlaylist", false)
      actions.delete(list)
      while actions.paths[.playlists] != [], .now < limit {
        try await Task.sleep(for: .milliseconds(5))
      }
      #expect(actions.paths[.playlists] == [])
    }
  }
}
