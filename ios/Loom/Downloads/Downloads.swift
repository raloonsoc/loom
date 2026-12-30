import Foundation
import LoomCore

/// The music of an account that is on the phone to be heard without connection.
@Observable
final class Downloads {
  private(set) var wanted = WantedDownloads() {
    didSet {
      songs = wanted.songs
      lists = [:]
      for list in wanted.lists {
        for id in Set(list.songs.map(\.id)) { lists[id, default: []].append(list.key) }
      }
    }
  }
  /// How far each list is.
  private(set) var progress: [DownloadList.Key: DownloadProgress] = [:]
  /// The size of each song on the phone, by its id.
  private(set) var ready: [String: Int] = [:]
  /// Songs that could not be brought. They are tried again the next time the app opens.
  private(set) var failed: Set<String> = []

  @ObservationIgnored private let account: UUID
  @ObservationIgnored private let client: SubsonicClient
  @ObservationIgnored private let files: AccountFiles
  @ObservationIgnored private let transfers: Transfers
  @ObservationIgnored private let extras: Extras
  @ObservationIgnored private let settings: Settings
  @ObservationIgnored private let folder: URL
  /// Each wanted song once, by its id.
  @ObservationIgnored private var songs: [String: Song] = [:]
  /// Which lists each song is in.
  @ObservationIgnored private var lists: [String: [DownloadList.Key]] = [:]
  @ObservationIgnored private let turn = Turn()
  @ObservationIgnored private var isRead = false
  @ObservationIgnored private var isClosed = false
  /// When each playlist was last asked for.
  @ObservationIgnored private var checked: [String: ContinuousClock.Instant] = [:]

  init(
    _ client: SubsonicClient, _ files: AccountFiles, _ transfers: Transfers, _ extras: Extras,
    _ settings: Settings, account: UUID, in root: URL = .applicationSupportDirectory
  ) {
    self.account = account
    self.client = client
    self.files = files
    self.transfers = transfers
    self.extras = extras
    self.settings = settings
    folder = Self.folder(of: account, in: root)
    transfers.on = { [weak self] in self?.happened($0) }
  }

  /// Goes away with the rest of the files of the account.
  nonisolated static func folder(of account: UUID, in root: URL) -> URL {
    AccountFiles.folder(of: account, in: root).appending(component: "Music")
  }

  // MARK: - What there is

  var usesMobileData: Bool { settings.downloadsOnMobile }

  var bytes: Int { ready.values.reduce(0, +) }

  /// The file of a song, if it is on the phone.
  func file(of song: Song) -> URL? {
    ready[song.id] == nil ? nil : folder.appending(component: song.fileName)
  }

  func has(_ song: Song) -> Bool { ready[song.id] != nil }

  /// Reads what is on the phone, and goes on with what is missing.
  func open() async {
    await turn { [self] in
      await readWanted()
      failed = []
      await look()
      await bringMissing()
    }
    extras.bring(wanted)
  }

  /// Another account is in use. The system goes on bringing the songs of this one.
  func close() {
    isClosed = true
    extras.stop()
  }

  /// Asks for the downloaded playlists that nobody has read for a while, in case they have changed.
  func catchUp(_ playlists: Playlists) async {
    if !settings.updatesDownloads { return }
    for list in wanted.lists where list.kind == .playlist {
      if isClosed { return }
      if let last = checked[list.id], last.duration(to: .now) < Self.patience { continue }
      do {
        try await playlists.open(list.id)
        checked[list.id] = .now
      } catch is ServerError {
        // It is not there anymore, but whoever downloaded it may still want to hear it.
        checked[list.id] = .now
      } catch { return }
    }
  }

  private func readWanted() async {
    if isRead { return }
    isRead = true
    if let kept: WantedDownloads = await files.read(Self.name) { wanted = kept }
  }

  /// The system may have brought songs while the app was closed.
  private func look() async {
    let sizes = await Self.sizes(in: folder)
    // A song may have come since then.
    ready = songs.compactMapValues { sizes[$0.fileName] ?? ready[$0.id] }
    progress = Dictionary(uniqueKeysWithValues: wanted.lists.map { ($0.key, $0.progress(ready)) })
    let names = Set(songs.values.map(\.fileName))
    await Self.erase(sizes.keys.filter { !names.contains($0) }, in: folder)
  }

  // MARK: - What is wanted

  func add(_ list: DownloadList) async { await change { $0.put(list) } }

  func add(_ song: Song) async { await change { $0.put(song) } }

  func remove(_ key: DownloadList.Key) async { await change { $0.remove(key) } }

  func removeSong(_ id: String) async { await change { $0.removeSong(id) } }

  /// The server has another version of a playlist.
  func update(_ list: Playlist) async {
    let key = DownloadList.Key(kind: .playlist, id: list.id)
    guard settings.updatesDownloads, let old = wanted[key],
      old.songs != list.songs || old.title != list.name
    else { return }
    await add(DownloadList(list))
  }

  private func change(_ edit: @escaping (inout WantedDownloads) -> Void) async {
    await turn { [self] in
      await readWanted()
      edit(&wanted)
      // It has to be known before any song comes.
      await files.write(wanted, to: Self.name)
      let pending = await transfers.pending(of: account).map(\.song)
      await transfers.cancel(account, only: Set(pending).subtracting(songs.keys))
      failed.formIntersection(songs.keys)
      await look()
      await bringMissing()
    }
    extras.bring(wanted)
  }

  private func bringMissing() async {
    let pending = Set(await transfers.pending(of: account).map(\.song))
    var asked = pending.union(ready.keys).union(failed)
    let missing = wanted.lists.flatMap(\.songs).filter { asked.insert($0.id).inserted }
    if missing.isEmpty || isClosed { return }
    await Self.make(folder)
    let new = missing.map {
      (Transfer(account: account, song: $0.id, file: $0.fileName), client.downloadURL($0.id))
    }
    await transfers.start(new, usesMobileData: settings.downloadsOnMobile)
  }

  /// Starts again, since what is on its way keeps the old choice.
  func mobileDataChanged() async {
    await turn { [self] in
      await transfers.cancel(account)
      await bringMissing()
    }
  }

  private func happened(_ event: Transfers.Event) {
    switch event {
    case .arrived(let transfer, let bytes):
      let id = transfer.song
      guard transfer.account == account, songs[id] != nil, ready[id] == nil else { return }
      ready[id] = bytes
      failed.remove(id)
      for key in lists[id] ?? [] { progress[key] = progress[key]?.adding(bytes) }
    case .failed(let transfer):
      if transfer.account == account { failed.insert(transfer.song) }
    }
  }

  // MARK: - Files

  @concurrent private static func sizes(in folder: URL) async -> [String: Int] {
    let files =
      (try? FileManager.default.contentsOfDirectory(
        at: folder, includingPropertiesForKeys: [.fileSizeKey])) ?? []
    return Dictionary(
      files.map {
        ($0.lastPathComponent, (try? $0.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0)
      }, uniquingKeysWith: { $1 })
  }

  @concurrent private static func erase(_ names: [String], in folder: URL) async {
    for name in names {
      try? FileManager.default.removeItem(at: folder.appending(component: name))
    }
  }

  @concurrent private static func make(_ folder: URL) async {
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
  }

  private static let name = "downloads"
  private static let patience = Duration.seconds(15 * 60)
}

extension DownloadList {
  init(_ album: Album) {
    self.init(
      kind: .album, id: album.id, title: album.name, artist: album.artist,
      coverArt: album.coverArt, songs: album.songs)
  }

  init(_ list: Playlist) {
    self.init(
      kind: .playlist, id: list.id, title: list.name, coverArt: list.coverArt, songs: list.songs)
  }
}
