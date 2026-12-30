import Foundation
import LoomCore

/// What an account has listened to. It is kept on the phone and told to the server when it answers.
@Observable
final class Plays {
  /// Goes up with each change, for those who show something made from it.
  private(set) var changes = 0

  /// When each song was last heard, only of the last days.
  @ObservationIgnored private(set) var heard: [String: Int] = [:]
  @ObservationIgnored private let client: SubsonicClient
  @ObservationIgnored private let files: AccountFiles
  @ObservationIgnored private var isTelling = false
  @ObservationIgnored private var isCopying = false
  /// How many are not in the copy of the server.
  @ObservationIgnored private var unsaved = 0
  /// The copy of the server has been read.
  @ObservationIgnored private var isRead = false
  @ObservationIgnored private var askedAt: ContinuousClock.Instant?

  init(_ client: SubsonicClient, _ files: AccountFiles) {
    self.client = client
    self.files = files
  }

  func open() async {
    let since = Int(Date.now.timeIntervalSince1970 * 1000) - Shuffle.week
    heard = await files.plays.lastHeard(since: since)
    await tell()
    await copy()
  }

  /// Any listening adds time. Only those that are done are told to the server.
  func record(_ play: PlayRecord) async {
    if play.done { heard[play.song] = play.started }
    await files.plays.add([play])
    changes += 1
    if play.done { await tell() }
    unsaved += 1
    if unsaved >= Self.saveEvery { await copy() }
  }

  /// In the order they were heard. Times are in milliseconds since 1970.
  func between(_ from: Int, _ until: Int) async -> [PlayRecord] {
    await files.plays.between(from, until)
  }

  func since(_ from: Int) async -> [PlayRecord] { await between(from, .max) }

  /// What fails waits for the next song, or for the next time the app opens.
  private func tell() async {
    if isTelling { return }
    isTelling = true
    defer { isTelling = false }
    while true {
      let some = await files.plays.untold()
      if some.isEmpty { return }
      for (id, play) in some {
        do {
          try await client.scrobble(Song(play), time: play.started, submission: true)
        } catch let error as ServerError where Self.gone.contains(error.code) {
          // A song the server no longer has would block the rest forever.
        } catch { return }
        await files.plays.told(id)
      }
    }
  }

  /// Keeps a copy on the servers that can hold one, and brings back what another phone left there. The
  /// server knows nothing else about how a song was heard.
  private func copy() async {
    if isCopying { return }
    isCopying = true
    defer { isCopying = false }
    do {
      let kept: Int? = await files.read(Self.place)
      var next = kept ?? 0
      if !isRead {
        if let askedAt, askedAt.duration(to: .now) < Self.askAgain { return }
        askedAt = .now
        guard try await readCopy(from: &next) else { return }
        isRead = true
      }
      while true {
        let some = await files.plays.unsaved()
        guard let last = some.last else { break }
        guard let page = try await client.savePlays(some.map(\.play)) else { return }
        await files.plays.saved(upTo: last.id)
        // Unless another phone added something in between, there is no need to read these back.
        if page.next == next + page.added { next = page.next }
        await files.write(next, to: Self.place)
      }
      unsaved = 0
    } catch {
      askedAt = nil
    }
  }

  /// False if the server does not keep any.
  private func readCopy(from next: inout Int) async throws -> Bool {
    while true {
      guard let page = try await client.savedPlays(after: next) else { return false }
      if page.next == next { return true }
      if page.next < next {
        // The server lost its copy, so everything goes up again.
        await files.plays.forgetSaved()
        next = 0
        continue
      }
      await files.plays.add(page.plays, isKnown: true)
      changes += 1
      next = page.next
      await files.write(next, to: Self.place)
    }
  }

  /// What servers answer when a song is not there.
  private static let gone: Set = [10, 70]
  private static let saveEvery = 20
  private static let askAgain = Duration.seconds(3600)
  private static let place = "history-next"
}
