import AVFoundation
import LoomCore
import OSLog

/// Plays one song after another, joined without a gap or overlapped.
@Observable
final class Player {
  private(set) var current: Track?
  private(set) var isPlaying = false
  /// It should sound, but there is nothing to play yet.
  private(set) var isWaiting = false
  /// What really sounds. Nil until it is known.
  private(set) var heard: Codec?
  /// Seconds that two songs sound together. Zero joins them without a gap.
  @ObservationIgnored var crossfade: TimeInterval = 0 {
    didSet { if crossfade != oldValue { planNext() } }
  }

  /// Songs louder than the rest are turned down.
  @ObservationIgnored var levelsVolume = true {
    didSet {
      if levelsVolume == oldValue { return }
      if leaving == nil, let current { deck.volume = volume(of: current) }
      if let next { spare?.deck.volume = volume(of: next.track) }
    }
  }

  @ObservationIgnored private(set) var deck = AVQueuePlayer()
  /// The deck of the previous song while it still sounds.
  @ObservationIgnored private(set) var leaving: AVQueuePlayer?
  /// Holds the next song when the deck cannot join it by itself.
  @ObservationIgnored private var spare: Spare?
  @ObservationIgnored private var next: Loaded?
  @ObservationIgnored private var playing: Loaded?
  @ObservationIgnored private var flacLength: TimeInterval?
  /// The deck will join the next song by itself, once it has it.
  @ObservationIgnored private var joinsAlone = false
  /// Finds out what sounds.
  @ObservationIgnored private(set) var hearing: Task<Void, Never>?
  @ObservationIgnored private var measuring: Task<Void, Never>?
  @ObservationIgnored private var farewell: Task<Void, Never>?
  @ObservationIgnored private var watches: [NSKeyValueObservation] = []
  @ObservationIgnored private var ticks: Any?
  @ObservationIgnored private var health: NSKeyValueObservation?
  @ObservationIgnored private var broken: (any NSObjectProtocol)?
  @ObservationIgnored private var end: (any NSObjectProtocol)?
  /// The song has ended, and the deck was told to stop there.
  @ObservationIgnored private var isOver = false
  /// Where the song was the last time it was known.
  @ObservationIgnored private var lastPosition: TimeInterval = 0
  /// Where it is going. The deck says where it was until it gets there.
  @ObservationIgnored private var target: TimeInterval?
  @ObservationIgnored private var seeks = 0
  @ObservationIgnored private let following: (Track) -> Track?
  @ObservationIgnored var on: (Event) -> Void = { _ in }

  enum Event {
    /// The next song has started by itself. What follows it is asked for right after this.
    case advanced
    case ended
    case failed(any Error)
    case sounding(Bool)
  }

  private struct Loaded {
    let track: Track
    let asset: AVURLAsset
    let item: AVPlayerItem
    let isPrecise: Bool

    init(_ track: Track, isPrecise: Bool = false) {
      self.track = track
      self.isPrecise = isPrecise
      asset = track.asset(isPrecise: isPrecise)
      item = AVPlayerItem(asset: asset)
    }

    /// The song has to be loaded in another way to go to the right place.
    var isLost: Bool { track.startsAnywhere || track.isGuessed && !isPrecise }

    /// Where the song is. What is loaded may start later.
    func position(_ time: CMTime) -> TimeInterval { track.start + time.seconds }

    /// Nil until the song says it.
    var length: TimeInterval? {
      if isLost, let duration = track.duration, duration > 0 { return duration }
      return item.duration.isNumeric ? item.duration.seconds : nil
    }
  }

  private final class Spare {
    enum Step { case loading, warming, ready, scheduled }

    let deck: AVQueuePlayer
    var step = Step.loading

    init(_ song: Loaded, volume: Float) {
      deck = AVQueuePlayer(playerItem: song.item)
      deck.volume = volume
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
    prepareSession()
    watch()
  }

  isolated deinit {
    farewell?.cancel()
    hearing?.cancel()
    measuring?.cancel()
    unwatch()
    forgetHealth()
  }

  private func prepareSession() {
    do {
      try AVAudioSession.sharedInstance().setCategory(
        .playback, mode: .default, policy: .longFormAudio)
      // Without it, songs with more than two channels may come mixed down to two.
      try AVAudioSession.sharedInstance().setSupportsMultichannelContent(true)
    } catch {
      Self.log.error("The music will stop in the background: \(error)")
    }
  }

  var position: TimeInterval {
    if let target { return target }
    guard let playing, playing.item.status == .readyToPlay, deck.currentItem === playing.item
    else { return lastPosition }
    return max(playing.position(deck.currentTime()), 0)
  }

  /// Nil until the song says it.
  var duration: TimeInterval? { playing?.length }

  func play(_ track: Track, at seconds: TimeInterval = 0) {
    load(track, at: seconds)
    deck.play()
  }

  private func load(_ track: Track, at seconds: TimeInterval) {
    sayGoodbye()
    dropNext()
    var track = track
    if track.startsAnywhere { track.start = seconds.rounded(.down) }
    let song = Loaded(track, isPrecise: track.isGuessed && seconds > 0)
    if seconds > 0, !track.startsAnywhere {
      song.item.seek(
        to: Self.time(seconds), toleranceBefore: .zero, toleranceAfter: .zero,
        completionHandler: nil)
    }
    deck.removeAllItems()
    deck.actionAtItemEnd = .advance
    deck.insert(song.item, after: nil)
    started(song, at: seconds)
    planNext()
  }

  func stop() {
    sayGoodbye()
    dropNext()
    forgetHealth()
    current = nil
    playing = nil
    hearing?.cancel()
    heard = nil
    deck.pause()
    deck.removeAllItems()
    changed()
  }

  /// iOS has restarted its audio, and nothing made before it works anymore.
  func rebuild() {
    stop()
    unwatch()
    deck = AVQueuePlayer()
    prepareSession()
    watch()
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
    // The deck keeps playing, or not, whatever it is given.
    if let playing, playing.isLost, seconds > 0 || playing.track.start > 0 {
      return load(playing.track, at: seconds)
    }
    sayGoodbye()
    unschedule()
    lastPosition = seconds
    target = seconds
    seeks += 1
    let seek = seeks
    deck.seek(to: Self.time(seconds), toleranceBefore: .zero, toleranceAfter: .zero) {
      [weak self] _ in
      Task { @MainActor in
        if let self, self.seeks == seek { self.target = nil }
      }
    }
  }

  private static func time(_ seconds: TimeInterval) -> CMTime {
    CMTime(seconds: seconds, preferredTimescale: 1000)
  }

  /// Asks again what follows, for when the queue has changed.
  func planNext() {
    dropNext()
    guard let playing, let track = following(playing.track) else { return }
    let song = Loaded(track)
    next = song
    guard overlap == 0, flacLength == nil else { return }
    measuring = Task {
      let length = await FlacLength.read(playing.track, playing.asset)
      guard !Task.isCancelled else { return }
      flacLength = length
      joinsAlone = length == nil
      checkEnd()
    }
  }

  private var overlap: TimeInterval {
    Crossfade.length(
      chosen: crossfade, current: playing?.length, next: next?.track.duration)
  }

  private func dropNext() {
    measuring?.cancel()
    measuring = nil
    joinsAlone = false
    if let next {
      if deck.currentItem === next.item {
        deck.remove(next.item)
      } else if deck.items().contains(next.item) {
        // Taking it away would interrupt the song that is playing.
        deck.actionAtItemEnd = .pause
      }
    }
    next = nil
    spare?.deck.pause()
    spare = nil
  }

  private func unschedule() {
    if spare?.step == .scheduled { planNext() }
  }

  /// The song after the last one starts without anyone asking for it.
  private func advanced(to song: Loaded) {
    started(song)
    on(.advanced)
    planNext()
  }

  private func started(_ song: Loaded, at seconds: TimeInterval = 0) {
    lastPosition = seconds
    target = nil
    seeks += 1
    current = song.track
    playing = song
    flacLength = nil
    joinsAlone = false
    isOver = false
    next = nil
    spare = nil
    deck.volume = volume(of: song.track)
    watchHealth(of: song.item)
    listen(to: song)
  }

  private func listen(to song: Loaded) {
    hearing?.cancel()
    hearing = nil
    heard = nil
    // The question may open one more connection, and only the files of the server need the answer.
    if song.track.isLive || song.track.isConverted { return }
    hearing = Task {
      let codec = await Codec.heard(in: song.asset)
      if !Task.isCancelled { heard = codec }
    }
  }

  func volume(of track: Track) -> Float { levelsVolume ? track.volume : 1 }

  private func watchHealth(of item: AVPlayerItem) {
    forgetHealth()
    let check = { @Sendable [weak self] in _ = Task { @MainActor in self?.checkHealth() } }
    health = item.observe(\.status, options: .initial) { _, _ in check() }
    broken = NotificationCenter.default.addObserver(
      forName: AVPlayerItem.failedToPlayToEndTimeNotification, object: item, queue: nil
    ) { [weak self] note in
      let error = note.userInfo?[AVPlayerItemFailedToPlayToEndTimeErrorKey] as? any Error
      Task { @MainActor in self?.failed(item, error) }
    }
    end = NotificationCenter.default.addObserver(
      forName: AVPlayerItem.didPlayToEndTimeNotification, object: item, queue: nil
    ) { [weak self] _ in
      Task { @MainActor in self?.reachedEnd(of: item) }
    }
  }

  private func reachedEnd(of item: AVPlayerItem) {
    guard item === playing?.item, deck.actionAtItemEnd == .pause else { return }
    isOver = true
    moved()
  }

  private func forgetHealth() {
    health = nil
    if let broken { NotificationCenter.default.removeObserver(broken) }
    broken = nil
    if let end { NotificationCenter.default.removeObserver(end) }
    end = nil
  }

  private func checkHealth() {
    guard let item = playing?.item, item.status == .failed else { return }
    failed(item, item.error)
  }

  private func failed(_ item: AVPlayerItem, _ error: (any Error)?) {
    guard item === playing?.item else { return }
    let position = position
    stop()
    lastPosition = position
    on(.failed(error ?? CocoaError(.fileReadUnknown)))
  }

  private func moved() {
    guard let playing, isOver || deck.currentItem !== playing.item else { return }
    // It leaves by itself a song that it cannot play.
    if playing.item.status == .failed { return checkHealth() }
    if isCut(playing) { return failed(playing.item, URLError(.networkConnectionLost)) }
    guard let next else {
      stop()
      return on(.ended)
    }
    if isOver {
      handOver(to: spare ?? Spare(next, volume: volume(of: next.track)))
      return deck.play()
    }
    if deck.currentItem === next.item { return advanced(to: next) }
    guard deck.currentItem == nil else { return }
    if let spare {
      let scheduled = spare.step == .scheduled
      take(spare)
      if !scheduled { deck.play() }
    } else {
      deck.insert(next.item, after: nil)
      deck.play()
    }
    advanced(to: next)
  }

  /// Nobody says how long a converted song is, so when the connection is lost it just ends early.
  private func isCut(_ song: Loaded) -> Bool {
    guard song.track.startsAnywhere, let length = song.track.duration else { return false }
    // Unless nothing more has come since the last time.
    return length - lastPosition > Self.missed && lastPosition - song.track.start > 1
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
      MainActor.assumeIsolated {
        guard let self else { return }
        self.lastPosition = self.position
        self.checkEnd()
      }
    }
  }

  private func unwatch() {
    watches = []
    if let ticks { deck.removeTimeObserver(ticks) }
    ticks = nil
  }

  private func changed() {
    isPlaying = current != nil && deck.timeControlStatus != .paused
    isWaiting = isPlaying && deck.timeControlStatus != .playing
    on(.sounding(isPlaying && !isWaiting))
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
    if joinsAlone { return join(next, to: playing) }
    let overlap = overlap
    guard let length = overlap > 0 ? playing.length : flacLength else { return }
    let left = length - playing.position(deck.currentTime())
    guard left.isFinite, left <= overlap + Self.headStart else { return }
    let spare = spare ?? Spare(next, volume: volume(of: next.track))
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

  /// The deck cannot give back a song that it had without a gap. So it gets the next one late, when it
  /// is not likely to change.
  private func join(_ next: Loaded, to playing: Loaded) {
    guard playing.item.status == .readyToPlay, !deck.items().contains(next.item) else { return }
    // The song may say that it is longer than it is.
    let length = [playing.length, playing.track.duration].compactMap(\.self).min() ?? 0
    let headStart = next.track.url.isFileURL ? Self.fileHeadStart : Self.headStart
    guard length - playing.position(deck.currentTime()) <= headStart else { return }
    if deck.actionAtItemEnd == .advance { return deck.insert(next.item, after: playing.item) }
    let spare = spare ?? Spare(next, volume: volume(of: next.track))
    self.spare = spare
    spare.warmUp()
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
    advanced(to: next)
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
    let to = volume(of: next.track)
    leaving = old
    take(spare)
    advanced(to: next)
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
    if let current { deck.volume = volume(of: current) }
  }

  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "Player")
  /// Seconds before it has to sound when the next song starts to load.
  private static let headStart: TimeInterval = 25
  /// The same, when it is on the phone.
  private static let fileHeadStart: TimeInterval = 5
  /// Seconds before the end when the start of the next song is fixed. The later, the fewer chances of
  /// having to undo it.
  private static let scheduledAhead: TimeInterval = 1
  /// Seconds that a song may end before what the server says it lasts.
  private static let missed: TimeInterval = 5
  private static let lastSound = Duration.seconds(1)
  private static let fadeStep = Duration.milliseconds(30)
  private static let fine: CMTimeScale = 1_000_000_000
}
