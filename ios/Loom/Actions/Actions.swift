import LoomCore
import PhotosUI
import SwiftUI

/// What the buttons and menus do, the same from every page, and where the app is.
@Observable
final class Actions {
  struct Message: Identifiable {
    let id = UUID()
    let text: String
    /// The name of its button, if it has one, and what it does.
    var button: String?
    var act: () -> Void = {}
  }

  struct Picked: Identifiable {
    let id = UUID()
    let songs: [Song]
  }

  enum Naming {
    /// With a name to begin with.
    case new([Song], named: String = "")
    case old(Playlist)
  }

  var tab = AppTab.home
  var paths: [AppTab: [Page]] = [:]
  /// The one that is open in Library.
  var section = LibrarySection.albums
  var isPlayerOpen = false
  /// The search has to be ready to type in.
  var wantsSearch = false

  private(set) var message: Message?
  /// Songs that need a playlist.
  var picked: Picked?
  var naming: Naming?
  var deleting: Playlist?
  /// The one that needs a picture.
  var covering: Playlist?

  @ObservationIgnored private let playback: Playback
  @ObservationIgnored private let library: Library
  @ObservationIgnored private let playlists: Playlists
  @ObservationIgnored private let downloads: Downloads
  @ObservationIgnored private let suggestions: ForYou

  init(
    _ playback: Playback, _ library: Library, _ playlists: Playlists, _ downloads: Downloads,
    _ suggestions: ForYou
  ) {
    self.playback = playback
    self.library = library
    self.playlists = playlists
    self.downloads = downloads
    self.suggestions = suggestions
    playback.onLoss = { [weak self] old in self?.offerToUndo("Queue replaced", old) }
  }

  // MARK: - Messages

  func say(_ text: String, button: String? = nil, act: @escaping () -> Void = {}) {
    message = Message(text: text, button: button, act: act)
    AccessibilityNotification.Announcement(text).post()
  }

  func close(_ old: Message) { if message?.id == old.id { message = nil } }

  private func offerToUndo(_ text: String, _ old: Playback.Snapshot) {
    if old.queue.isEmpty { return say(text) }
    say(text, button: "Undo") { [playback] in playback.restore(old) }
  }

  /// Tells what went wrong, if anything does.
  @discardableResult
  func attempt(_ work: @escaping () async throws -> Void) -> Task<Void, Never> {
    Task {
      do { try await work() } catch is CancellationError {} catch { say(error.friendly) }
    }
  }

  // MARK: - Places

  /// Opens a page where the person is.
  func open(_ page: Page) {
    isPlayerOpen = false
    // Every other tab keeps what it had.
    paths[tab, default: []].append(page)
  }

  func findSongs() {
    tab = .search
    paths[.search] = []
    wantsSearch = true
  }

  // MARK: - The queue

  func playNext(_ songs: [Song]) {
    let old = playback.snapshot
    playback.edit { $0.playNext(songs) }
    offerToUndo(songs.count == 1 ? "Playing next" : "\(songs.count) songs playing next", old)
  }

  func addToQueue(_ songs: [Song]) {
    let old = playback.snapshot
    playback.edit { $0.addToQueue(songs) }
    offerToUndo(songs.count == 1 ? "Added to queue" : "\(songs.count) songs added to queue", old)
  }

  // MARK: - What has songs

  func with(_ album: Album, _ use: @escaping ([Song]) -> Void) {
    attempt { [self] in
      let songs = try await library.album(album).songs
      if songs.isEmpty { say("This album has no songs") } else { use(songs) }
    }
  }

  func with(_ list: Playlist, _ use: @escaping ([Song]) -> Void) {
    attempt { [self] in
      let songs = try await playlists.songs(of: list.id)
      if songs.isEmpty { say("This playlist is empty") } else { use(songs) }
    }
  }

  // MARK: - The whole library

  /// Any songs of it. Without connection, only those that can be heard.
  @discardableResult
  func shuffleLibrary(_ connection: Connection? = nil) -> Task<Void, Never> {
    attempt { [self] in
      guard var songs = await library.allSongs() else {
        return say("Couldn't read your library")
      }
      if songs.isEmpty { return say("Your library is empty") }
      let connection = if let connection { connection } else { await Connection.current() }
      if connection.isOffline { songs = songs.filter(downloads.has) }
      if songs.isEmpty { return say("Nothing is downloaded to play offline") }
      var random = SystemRandomNumberGenerator()
      // The whole queue is saved each time it changes.
      let some = Shuffle.some(of: songs, most: Self.mostShuffled, using: &random)
      playback.shuffle(some, source: "Library")
    }
  }

  // MARK: - Artists

  func play(_ artist: Artist) {
    attempt { [self] in
      let songs = try await library.songs(of: artist)
      if songs.isEmpty { return say("This artist has no songs") }
      playback.play(songs, source: artist.name)
    }
  }

  @discardableResult
  func startMix(of artist: Artist) -> Task<Void, Never> {
    attempt { [self] in
      let songs = try await library.mix(of: artist)
      if songs.isEmpty { return say("No mix is available for this artist") }
      playback.play(songs, source: "\(artist.name) mix")
    }
  }

  // MARK: - Downloads

  func download(_ album: Album) {
    attempt { [self] in
      let whole = DownloadList(try await library.keep(album))
      if whole.songs.isEmpty { return say("This album has no songs") }
      await download(whole)
    }
  }

  func download(_ list: Playlist) {
    attempt { [self] in
      var whole = list
      whole.songs = try await playlists.songs(of: list.id)
      if whole.songs.isEmpty { return say("This playlist is empty") }
      await download(DownloadList(whole))
    }
  }

  func download(_ song: Song) {
    attempt { [self] in
      await downloads.add(song)
      await sayDownloading(song.title)
    }
  }

  private func download(_ list: DownloadList) async {
    await downloads.add(list)
    await sayDownloading(list.title)
  }

  private func sayDownloading(_ name: String) async {
    let isExpensive = await Connection.current().isExpensive
    let waits = isExpensive && !downloads.usesMobileData
    say(waits ? "\(name) will download on Wi-Fi" : "Downloading \(name)")
  }

  func removeDownload(_ key: DownloadList.Key) {
    guard let list = downloads.wanted[key] else { return }
    attempt { [self] in
      await downloads.remove(key)
      say("Download removed", button: "Undo") { [downloads] in Task { await downloads.add(list) } }
    }
  }

  func removeDownload(_ song: Song) {
    attempt { [self] in
      await downloads.removeSong(song.id)
      say("Download removed", button: "Undo") { [downloads] in Task { await downloads.add(song) } }
    }
  }

  // MARK: - Hearts

  func toggleStar(_ song: Song) { toggleStar(song.id, .song) }

  func toggleStar(_ artist: Artist) { toggleStar(artist.id, .artist) }

  private func toggleStar(_ id: String, _ kind: StarKind) {
    let on = !library.starred.contains(id)
    attempt { [library] in try await library.setStarred(id, kind, on) }
  }

  func toggleStar(_ album: Album) {
    let on = !library.isStarred(album)
    attempt { [library] in try await library.setStarred(album, on) }
  }

  // MARK: - Suggestions

  func hide(_ song: Song) {
    suggestions.hide(song)
    say("\(song.title) won't be suggested", button: "Undo") { [suggestions] in
      suggestions.hide(song, false)
    }
  }

  func suggestAgain(_ song: Song) { suggestions.hide(song, false) }

  // MARK: - Playlists

  func create(_ name: String, with songs: [Song]) {
    attempt { [self] in
      try await playlists.create(name, songs: songs)
      say("\(name) created")
    }
  }

  func rename(_ list: Playlist, to name: String) {
    if name == list.name { return }
    attempt { [playlists] in try await playlists.rename(list.id, to: name) }
  }

  /// Nil for the usual one.
  func setCover(of list: Playlist, to picture: PhotosPickerItem?) {
    attempt { [self] in
      var data: Data?
      if let picture {
        data = try await picture.loadTransferable(type: Data.self)
        if data == nil { throw CoverPicture.Unreadable() }
      }
      try await playlists.setCover(list.id, data)
      say(picture == nil ? "Using the automatic cover" : "Cover changed")
    }
  }

  func delete(_ list: Playlist) {
    attempt { [self] in
      try await playlists.delete(list.id)
      await downloads.remove(.init(kind: .playlist, id: list.id))
      for tab in paths.keys { paths[tab]?.removeAll { $0.isOf(list) } }
      say("\(list.name) deleted")
    }
  }

  func add(_ songs: [Song], to list: Playlist) {
    attempt { [self] in
      let repeated = try await playlists.add(songs, to: list.id)
      if repeated.isEmpty { return say("Added to \(list.name)") }
      say(
        songs.count == 1
          ? "Already in \(list.name)" : "\(repeated.count) already in \(list.name)",
        button: "Add anyway"
      ) { [weak self] in self?.add(all: repeated, to: list) }
    }
  }

  private func add(all songs: [Song], to list: Playlist) {
    attempt { [self] in
      try await playlists.add(all: songs, to: list.id)
      say("Added to \(list.name)")
    }
  }

  func remove(_ song: Song, at index: Int, from list: Playlist) {
    attempt { [self] in
      try await playlists.remove(song, at: index, from: list.id)
      // The server only adds at the end, so that is where it goes back to.
      say("Removed from \(list.name)", button: "Undo") { [weak self] in
        self?.add(all: [song], to: list)
      }
    }
  }

  func move(_ index: Int, to place: Int, in list: Playlist) {
    attempt { [playlists] in try await playlists.move(index, to: place, in: list.id) }
  }

  private static let mostShuffled = 500
}

extension Page {
  fileprivate func isOf(_ list: Playlist) -> Bool {
    if case .playlist(let shown) = self { shown.id == list.id } else { false }
  }
}
