import LoomCore
import UIKit

/// The queue that the server keeps for every app of an account. There is only one, and the last app to
/// save it wins, so only what someone has played here is saved.
@Observable
final class SharedQueue {
  /// What another app left, for as long as it is worth offering.
  private(set) var offer: ServerQueue?
  /// What was here before going on with the queue of another app.
  private(set) var parked: Playback.Snapshot?

  @ObservationIgnored private let here: () -> Playback.Snapshot?
  @ObservationIgnored private var client: SubsonicClient?
  @ObservationIgnored private var saved: SavedQueue?
  @ObservationIgnored private var past = SavedQueue.Handover()
  @ObservationIgnored private var opening: Task<Void, Never>?
  @ObservationIgnored private var asking: Task<Void, Never>?
  @ObservationIgnored private var waiting: Task<Void, Never>?
  @ObservationIgnored private var sending: Task<Void, Never>?
  @ObservationIgnored private var timeAwake = UIBackgroundTaskIdentifier.invalid

  /// `here` is what plays in this app.
  init(_ here: @escaping () -> Playback.Snapshot?) { self.here = here }

  isolated deinit {
    for task in [opening, asking, waiting] { task?.cancel() }
  }

  func use(_ client: SubsonicClient?, _ saved: SavedQueue?) {
    for task in [opening, asking, waiting] { task?.cancel() }
    self.client = client
    self.saved = saved
    offer = nil
    parked = nil
    past = SavedQueue.Handover()
    guard let saved else { return }
    opening = Task {
      let (past, parked) = (await saved.handover(), await saved.parked())
      if Task.isCancelled { return }
      // Something may have played before the phone answered.
      if self.past.used == nil { self.past = past }
      if self.parked == nil { self.parked = parked }
    }
  }

  // MARK: - Going on with the queue of another app

  /// Looks for what another app has left. Nothing must be playing.
  func ask() {
    asking?.cancel()
    guard let client else { return }
    asking = Task {
      await opening?.value
      // A server without queues, or without connection, has nothing to offer.
      guard let found = try? await client.playQueue(), !Task.isCancelled, let here = here()
      else { return }
      let isNews = found.isNews(
        since: past.used, dismissed: past.dismissed, here: here.queue, at: here.position)
      offer = isNews ? found : nil
    }
  }

  /// What to play to go on with the offer. What was here is set aside.
  func accept() -> Playback.Snapshot? {
    guard let offer, let own = here() else { return nil }
    dismissOffer()
    if !own.queue.isEmpty { park(own) }
    return Playback.Snapshot(
      queue: PlayQueue(offer, repeats: own.queue.repeats),
      position: TimeInterval(offer.position) / 1000)
  }

  func dismissOffer() {
    past.dismissed = offer?.changed
    keepPast()
    offer = nil
  }

  /// What was set aside, to play it again.
  func takeBack() -> Playback.Snapshot? {
    defer { dismissParked() }
    return parked
  }

  func dismissParked() { park(nil) }

  private func park(_ own: Playback.Snapshot?) {
    parked = own
    Task { [saved] in await saved?.park(own) }
  }

  // MARK: - Saving

  func playingStarted() {
    asking?.cancel()
    offer = nil
    markUse()
  }

  /// What other apps left before this is old news.
  func markUse() {
    past.used = .now
    keepPast()
  }

  private func keepPast() { Task { [saved, past] in await saved?.write(past) } }

  /// Waits a little, because changes often come together.
  func saveSoon() {
    waiting?.cancel()
    waiting = Task {
      try? await Task.sleep(for: Self.calm)
      if !Task.isCancelled { save() }
    }
  }

  func save() {
    waiting?.cancel()
    markUse()
    guard let client, let now = here() else { return }
    let before = sending
    before?.cancel()
    stayAwake()
    sending = Task {
      // An older save must not arrive after this one.
      await before?.value
      if Task.isCancelled { return }
      // If it fails, the next change tries again.
      try? await client.savePlayQueue(now.queue, position: Int(now.position * 1000))
      if !Task.isCancelled { rest() }
    }
  }

  /// Once the music is paused, iOS would suspend the app before the server hears of it.
  private func stayAwake() {
    if timeAwake != .invalid { return }
    timeAwake = UIApplication.shared.beginBackgroundTask { [weak self] in
      self?.sending?.cancel()
      self?.rest()
    }
  }

  private func rest() {
    UIApplication.shared.endBackgroundTask(timeAwake)
    timeAwake = .invalid
  }

  private static let calm = Duration.milliseconds(1500)
}
