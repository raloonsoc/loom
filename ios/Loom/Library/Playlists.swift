import Foundation
import LoomCore

/// The playlists of an account. A change in the songs of one is shown at once, and goes back to how it
/// was if the server refuses it.
@Observable
final class Playlists {
  /// As they are listed. Nil until they are known.
  private(set) var all: [Playlist]?
  private(set) var order = PlaylistOrder()
  /// Why they could not be read.
  private(set) var error: (any Error)?
  /// Those that have been opened, with their songs.
  private(set) var opened: [String: Playlist] = [:]
  /// Only some servers let anyone choose their covers.
  private(set) var canChangeCovers = false

  /// Told each time the songs of one come from the server.
  @ObservationIgnored var onRead: ((Playlist) -> Void)?

  @ObservationIgnored private let client: SubsonicClient
  @ObservationIgnored private let files: AccountFiles
  @ObservationIgnored private let listTurn = Turn()
  /// The changes of a playlist are sent in order.
  @ObservationIgnored private var turns: [String: Turn] = [:]
  /// Those opened, as the server has them.
  @ObservationIgnored private var saved: [String: Playlist] = [:]
  /// How many changes of each one the server has not answered.
  @ObservationIgnored private var changing: [String: Int] = [:]
  @ObservationIgnored private var isRead = false

  init(_ client: SubsonicClient, _ files: AccountFiles) {
    self.client = client
    self.files = files
  }

  // MARK: - All of them

  func open() async {
    await listTurn { [self] in
      if !isRead {
        isRead = true
        order = await files.read(Self.order) ?? order
        let kept: [Playlist]? = await files.read(Self.lists)
        all = kept.map(order.arrange)
      }
      do {
        let fresh = try await client.playlists()
        all = order.arrange(fresh)
        error = nil
        await files.write(fresh, to: Self.lists)
        if !canChangeCovers { canChangeCovers = (try? await client.canChangeCovers()) ?? false }
      } catch {
        self.error = error
      }
    }
  }

  func arrange(_ new: PlaylistOrder) {
    order = new
    all = all.map(new.arrange)
    Task { await files.write(new, to: Self.order) }
  }

  func create(_ name: String, songs: [Song] = []) async throws {
    _ = try await client.createPlaylist(name, songs: songs.map(\.id))
    await open()
  }

  func rename(_ id: String, to name: String) async throws {
    try await client.renamePlaylist(id, to: name)
    await open()
  }

  /// Without a picture, it gets its usual cover back.
  func setCover(_ id: String, _ picture: Data?) async throws {
    var jpeg: Data?
    if let picture { jpeg = try await CoverPicture.jpeg(from: picture) }
    try await client.setPlaylistCover(id, image: jpeg)
    await open()
  }

  func delete(_ id: String) async throws {
    try await inTurn(id) { [client] in try await client.deletePlaylist(id) }
    all?.removeAll { $0.id == id }
    opened[id] = nil
    saved[id] = nil
    await files.erase(Self.file(id))
    await open()
  }

  // MARK: - One

  /// Shows what was kept, and then what the server says.
  func open(_ id: String) async throws {
    if opened[id] == nil, let kept: Playlist = await files.read(Self.file(id)), saved[id] == nil {
      show(kept)
    }
    try await inTurn(id) { [self] in try await read(id) }
  }

  /// The songs it has now, or the last ones known without connection.
  func songs(of id: String) async throws -> [Song] {
    do { try await open(id) } catch { if opened[id] == nil { throw error } }
    return opened[id]?.songs ?? []
  }

  private func read(_ id: String) async throws {
    let fresh = try await client.playlist(id)
    show(fresh)
    onRead?(fresh)
    await files.write(fresh, to: Self.file(id))
  }

  private func show(_ list: Playlist) {
    saved[list.id] = list
    // What is on screen is ahead of the server until it answers.
    if changing[list.id] == nil { opened[list.id] = list }
  }

  /// Moves the song at `index` to `place`.
  func move(_ index: Int, to place: Int, in id: String) async throws {
    guard index != place, let seen = opened[id]?.songs.map(\.id) else { return }
    try await change(id) {
      if $0.indices.contains(index) { $0.insert($0.remove(at: index), at: min(place, $0.count)) }
    } tell: {
      try await $0.move(index, to: place, in: seen, ofPlaylist: id)
    }
  }

  func remove(_ song: Song, at index: Int, from id: String) async throws {
    try await change(id) {
      if $0.indices.contains(index), $0[index].id == song.id { $0.remove(at: index) }
    } tell: {
      try await $0.remove(song.id, at: index, fromPlaylist: id)
    }
  }

  /// Leaves out the songs it already has, and says which ones.
  func add(_ songs: [Song], to id: String) async throws -> [Song] {
    let there = Set(try await client.playlist(id).songs.map(\.id))
    let new = songs.filter { !there.contains($0.id) }
    if !new.isEmpty { try await add(all: new, to: id) }
    return songs.filter { there.contains($0.id) }
  }

  func add(all songs: [Song], to id: String) async throws {
    try await change(id) {
      $0 += songs
    } tell: {
      try await $0.add(songs.map(\.id), toPlaylist: id)
    }
  }

  private func change(
    _ id: String, _ edit: @escaping (inout [Song]) -> Void,
    tell: @escaping (SubsonicClient) async throws -> Void
  ) async throws {
    opened[id].edit(edit)
    changing[id, default: 0] += 1
    defer { Task { await open() } }
    try await inTurn(id) { [self] in
      let result: Result<Void, any Error>
      do {
        try await tell(client)
        saved[id].edit(edit)
        result = .success(())
      } catch {
        result = .failure(error)
        // Also the changes made on top of this one, which no longer make sense.
        opened[id] = saved[id]
      }
      let left = (changing[id] ?? 1) - 1
      changing[id] = left > 0 ? left : nil
      if left <= 0 { opened[id] = saved[id] }
      // An answer lost on its way does not mean that nothing changed.
      try? await read(id)
      try result.get()
    }
  }

  private func inTurn(_ id: String, _ work: @escaping () async throws -> Void) async throws {
    let turn = turns[id] ?? Turn()
    turns[id] = turn
    try await turn(work)
  }

  private static func file(_ id: String) -> String { "playlist-\(id)" }
  private static let lists = "playlists"
  private static let order = "order"
}

extension Playlist? {
  fileprivate mutating func edit(_ change: (inout [Song]) -> Void) {
    guard var list = self else { return }
    change(&list.songs)
    self = list
  }
}
