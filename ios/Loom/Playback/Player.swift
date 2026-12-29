import AVFoundation
import LoomCore
import OSLog

/// Plays one song after another, joined without a gap or overlapped.
@Observable
final class Player {
  private(set) var current: Track?
  private(set) var isPlaying = false
  /// Seconds that two songs sound together. Zero joins them without a gap.
  @ObservationIgnored var crossfade: TimeInterval = 0 {
    didSet { if crossfade != oldValue { planNext() } }
  }

  @ObservationIgnored private(set) var deck = AVQueuePlayer()
  /// The deck of the previous song while it still sounds.
  @ObservationIgnored private(set) var leaving: AVQueuePlayer?
  /// Holds the next song when the deck cannot join it by itself.
  @ObservationIgnored private var spare: Spare?
  @ObservationIgnored private var next: Loaded?
  @ObservationIgnored private var playing: Loaded?
  @ObservationIgnored private var flacLength: TimeInterval?
  @ObservationIgnored private var measuring: Task<Void, Never>?
  @ObservationIgnored private var farewell: Task<Void, Never>?
  @ObservationIgnored private var watches: [NSKeyValueObservation] = []
  @ObservationIgnored private var ticks: Any?
  @ObservationIgnored private let following: (Track) -> Track?

  private struct Loaded {
    let track: Track
    let asset: AVURLAsset
    let item: AVPlayerItem

    init(_ track: Track) {
      self.track = track
      asset = AVURLAsset(url: track.url)
      item = AVPlayerItem(asset: asset)
    }
  }

  private final class Spare {
    enum Step { case loading, warming, ready, scheduled }

    let deck: AVQueuePlayer
    var step = Step.loading

    init(_ song: Loaded) {
      deck = AVQueuePlayer(playerItem: song.item)
      deck.volume = song.track.volume
      // A start can only be scheduled on a player that does not wait by itself.
      deck.automaticallyWaitsToMinimizeStalling = false
    }

    func warmUp() {
      guard step == .loading, deck.status == .readyToPlay,
        deck.currentItem?.status == .readyToPlay
      else { return }
      step = .warming
      deck.preroll(atRate: 1) { [weak self] done in
        Task { @MainActor in
          if let self, self.step == .warming { self.step = done ? .ready : .loading }
        }
      }
    }
  }

  init(following: @escaping (Track) -> Track?) {
    self.following = following
    do {
      try AVAudioSession.sharedInstance().setCategory(
        .playback, mode: .default, policy: .longFormAudio)
    } catch {
      Self.log.error("The music will stop in the background: \(error)")
    }
    watch()
  }

  isolated deinit {
    farewell?.cancel()
    measuring?.cancel()
    unwatch()
  }

  func play(_ track: Track) {
    sayGoodbye()
    dropNext()
    let song = Loaded(track)
    deck.removeAllItems()
    deck.insert(song.item, after: nil)
    started(song)
    deck.play()
  }

  func pause() {
    sayGoodbye()
    deck.pause()
    unschedule()
  }

  func resume() {
    guard current != nil else { return }
    deck.play()
  }

  func seek(to seconds: TimeInterval) {
    sayGoodbye()
    unschedule()
    deck.seek(
      to: CMTime(seconds: seconds, preferredTimescale: 1000), toleranceBefore: .zero,
      toleranceAfter: .zero)
  }

  /// Asks again what follows, for when the queue has changed.
  func planNext() {
    dropNext()
    guard let playing, let track = following(playing.track) else { return }
    let song = Loaded(track)
    next = song
    guard overlap == 0, flacLength == nil else { return }
    measuring = Task {
      let length = await FlacLength.read(playing.asset)
      guard !Task.isCancelled else { return }
      flacLength = length
      if length == nil { deck.insert(song.item, after: playing.item) }
    }
  }

  private var overlap: TimeInterval {
    Crossfade.length(
      chosen: crossfade, current: playing?.item.duration.seconds, next: next?.track.duration)
  }

  private func dropNext() {
    measuring?.cancel()
    measuring = nil
    if let next, deck.items().contains(next.item) { deck.remove(next.item) }
    next = nil
    spare?.deck.pause()
    spare = nil
  }

  private func unschedule() {
    if spare?.step == .scheduled { planNext() }
  }

  private func started(_ song: Loaded) {
    current = song.track
    playing = song
    flacLength = nil
    next = nil
    spare = nil
    deck.volume = song.track.volume
    planNext()
  }

  private func moved() {
    guard let playing, deck.currentItem !== playing.item else { return }
    guard let next else {
      current = nil
      self.playing = nil
      return changed()
    }
    if deck.currentItem === next.item { return started(next) }
    guard deck.currentItem == nil else { return }
    if let spare {
      let scheduled = spare.step == .scheduled
      take(spare)
      if !scheduled { deck.play() }
    } else {
      deck.insert(next.item, after: nil)
      deck.play()
    }
    started(next)
  }

  private func watch() {
    let moved = { @Sendable [weak self] in _ = Task { @MainActor in self?.moved() } }
    let changed = { @Sendable [weak self] in _ = Task { @MainActor in self?.changed() } }
    watches = [
      deck.observe(\.currentItem) { _, _ in moved() },
      deck.observe(\.timeControlStatus) { _, _ in changed() },
    ]
    let often = CMTime(value: 1, timescale: 10)
    ticks = deck.addPeriodicTimeObserver(forInterval: often, queue: .main) { [weak self] _ in
      MainActor.assumeIsolated { self?.checkEnd() }
    }
  }

  private func unwatch() {
    watches = []
    if let ticks { deck.removeTimeObserver(ticks) }
    ticks = nil
  }

  private func changed() {
    isPlaying = current != nil && deck.timeControlStatus != .paused
    // If the song stops to load, the next one would come in too early.
    if deck.currentItem === playing?.item, deck.timeControlStatus != .playing { unschedule() }
  }

  private func take(_ other: Spare) {
    unwatch()
    deck = other.deck
    deck.automaticallyWaitsToMinimizeStalling = true
    spare = nil
    watch()
    changed()
  }

  private func checkEnd() {
    guard let next, let playing, deck.rate > 0, deck.currentItem === playing.item else { return }
    let overlap = overlap
    guard let length = overlap > 0 ? playing.item.duration.seconds : flacLength else { return }
    let left = length - deck.currentTime().seconds
    guard left.isFinite, left <= overlap + Self.headStart else { return }
    let spare = spare ?? Spare(next)
    self.spare = spare
    spare.warmUp()
    if overlap > 0 {
      if left <= overlap, left > 0, leaving == nil, spare.step == .ready {
        startFade(into: spare, lasting: left)
      }
    } else if spare.step == .scheduled {
      if left <= 0 { handOver(to: spare) }
    } else if spare.step == .ready, left <= Self.scheduledAhead, left > 0 {
      schedule(spare, at: length, of: playing.item)
    }
  }

  private func schedule(_ spare: Spare, at length: TimeInterval, of item: AVPlayerItem) {
    guard let timebase = item.timebase, deck.timeControlStatus == .playing else { return }
    let end = CMTime(seconds: length, preferredTimescale: Self.fine)
    spare.deck.setRate(
      1, time: .zero,
      atHostTime: CMSyncConvertTime(end, from: timebase, to: CMClockGetHostTimeClock()))
    spare.step = .scheduled
  }

  private func handOver(to spare: Spare) {
    guard let next else { return }
    sayGoodbye()
    leaving = deck
    take(spare)
    started(next)
    farewell = Task { [weak self] in
      // What is left may still be on its way to wireless headphones.
      try? await Task.sleep(for: Self.lastSound)
      if !Task.isCancelled { self?.sayGoodbye() }
    }
  }

  private func startFade(into spare: Spare, lasting seconds: TimeInterval) {
    guard let next else { return }
    let old = deck
    let from = old.volume
    let to = next.track.volume
    leaving = old
    take(spare)
    started(next)
    deck.volume = 0
    deck.play()
    farewell = Task { [weak self, deck] in
      let start = ContinuousClock.now
      while !Task.isCancelled {
        let progress = (ContinuousClock.now - start) / .seconds(seconds)
        let volumes = Crossfade.volumes(at: progress)
        old.volume = from * volumes.leaving
        deck.volume = to * volumes.entering
        if progress >= 1 { break }
        try? await Task.sleep(for: Self.fadeStep)
      }
      if !Task.isCancelled { self?.sayGoodbye() }
    }
  }

  private func sayGoodbye() {
    farewell?.cancel()
    farewell = nil
    guard let leaving else { return }
    leaving.pause()
    self.leaving = nil
    if let current { deck.volume = current.volume }
  }

  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "Player")
  /// Seconds before it has to sound when the next song starts to load.
  private static let headStart: TimeInterval = 10
  /// Seconds before the end when the start of the next song is fixed. The later, the fewer chances of
  /// having to undo it.
  private static let scheduledAhead: TimeInterval = 1
  private static let lastSound = Duration.seconds(1)
  private static let fadeStep = Duration.milliseconds(30)
  private static let fine: CMTimeScale = 1_000_000_000
}
