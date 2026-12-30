import AVFoundation
import LoomCore
import Network
import UIKit

/// What plays and in which order. It works without any screen.
@Observable
final class Playback {
  enum Trouble { case reconnecting, offline }

  private(set) var queue = PlayQueue()
  /// What was asked for: true while it loads too.
  private(set) var isPlaying = false
  /// The connection is lost, and it keeps trying.
  private(set) var trouble: Trouble?
  /// What went wrong, until someone has read it.
  var problem: String?
  /// Told what was playing when other music takes the place of songs added by hand.
  @ObservationIgnored var onLoss: ((Snapshot) -> Void)?
  /// Changes when the position jumps within a song.
  private(set) var jumps = 0

  @ObservationIgnored private(set) lazy var player = Player { [weak self] track in
    self?.following(track)
  }
  @ObservationIgnored private var client: SubsonicClient?
  @ObservationIgnored private var saved: SavedQueue?
  /// The song on the phone, if it is there.
  @ObservationIgnored private var file: (Song) -> URL? = { _ in nil }
  @ObservationIgnored private var restoring: Task<Void, Never>?
  @ObservationIgnored private var saving: Task<Void, Never>?
  @ObservationIgnored private var beating: Task<Void, Never>?
  @ObservationIgnored private var trying: Task<Void, Never>?
  /// Looks for where a station is really heard.
  @ObservationIgnored private var tuning: Task<Void, Never>?
  /// A station has gone quiet.
  @ObservationIgnored private var stalling: Task<Void, Never>?
  @ObservationIgnored private var watching: [Task<Void, Never>] = []
  /// What plays when this song ends. Kept, because shuffling again gives another order.
  @ObservationIgnored private var planned: PlayQueue?
  /// Where to start when the player holds nothing.
  @ObservationIgnored private var resting: TimeInterval = 0
  @ObservationIgnored private var listen: Listen?
  @ObservationIgnored private var isAnnounced = false
  /// A call took the sound away from a song that was playing.
  @ObservationIgnored private var isInterrupted = false
  @ObservationIgnored private var unplayable = 0
  @ObservationIgnored private var secondChance: String?

  init() {
    player.on = { [weak self] event in self?.happened(event) }
    watch()
  }

  isolated deinit {
    for task in watching { task.cancel() }
    for task in [restoring, saving, beating, trying, tuning, stalling] { task?.cancel() }
  }

  var current: Song? { queue.current?.song }
  /// It should sound but does not yet.
  var isWaiting: Bool { isPlaying && (trouble != nil || !player.isPlaying || player.isWaiting) }
  var position: TimeInterval { player.current == nil ? resting : player.position }
  /// Zero when it has none.
  var duration: TimeInterval {
    current?.isLive == true ? 0 : player.duration ?? TimeInterval(current?.duration ?? 0)
  }

  // MARK: - Accounts

  /// Brings back what was playing with that account. Nil when nobody is signed in.
  func use(
    _ client: SubsonicClient?, savedIn saved: SavedQueue?,
    file: @escaping (Song) -> URL? = { _ in nil }
  ) {
    leave()
    self.file = file
    self.client = client
    self.saved = saved
    guard let saved else { return }
    restoring = Task {
      guard let old = await saved.read(), !Task.isCancelled, queue.isEmpty else { return }
      load(old.queue, at: old.position, play: false)
    }
  }

  private func leave() {
    if let saved, let id = queue.current?.id {
      Task { [queue, position] in
        await saved.write(queue)
        await saved.write(position, of: id)
      }
    }
    saving?.cancel()
    restoring?.cancel()
    endListen()
    endTrouble()
    beating?.cancel()
    player.stop()
    queue = PlayQueue()
    planned = nil
    isPlaying = false
    resting = 0
    client = nil
    saved = nil
  }

  // MARK: - Orders

  func play(_ songs: [Song], from start: Int = 0, source: String? = nil) {
    if songs.isEmpty { return }
    var new = PlayQueue(songs, start: start, source: source, repeats: queue.repeats)
    if queue.isShuffled { new = new.shuffle(order) }
    replace(new)
  }

  func shuffle(_ songs: [Song], source: String? = nil) {
    if songs.isEmpty { return }
    replace(PlayQueue(shuffling: songs, source: source, repeats: queue.repeats, order: order))
  }

  func jump(to id: Int) { load(anew: queue.jump(to: id)) }

  private func replace(_ new: PlayQueue) {
    let old = snapshot
    load(anew: new)
    if old.queue.pendingManual > 0 { onLoss?(old) }
  }

  private func load(anew new: PlayQueue) {
    startAnew()
    load(new, play: true)
  }

  /// Asked for by hand, so songs that failed before are tried again.
  private func startAnew() {
    unplayable = 0
    secondChance = nil
    isInterrupted = false
  }

  func toggle() { if isPlaying { pause() } else { resume() } }

  func resume() {
    guard current != nil else { return }
    startAnew()
    isPlaying = true
    if player.current == nil { start() } else { player.resume() }
    announce()
    beat()
  }

  func pause() {
    isPlaying = false
    isInterrupted = false
    if trouble != nil || current?.isLive == true {
      // A station is not taken up where it was left: it goes on without its listeners.
      endTrouble()
      player.stop()
    } else {
      resting = position
      player.pause()
    }
    beating?.cancel()
    keepPosition()
  }

  func seek(to seconds: TimeInterval) {
    guard let current, !current.isLive else { return }
    let seconds = min(max(seconds, 0), duration)
    resting = seconds
    if player.current != nil { player.seek(to: seconds) }
    jumps += 1
    keepPosition()
  }

  func next() {
    if let new = queue.next(order) { load(new, play: isPlaying) }
  }

  func previous() {
    if let new = queue.previous(), position < Self.startsAgainAfter || current?.isLive == true {
      load(new, play: isPlaying)
    } else {
      seek(to: 0)
    }
  }

  func toggleShuffle() { edit { $0.isShuffled ? $0.unshuffle() : $0.shuffle(order) } }

  func cycleRepeat() {
    edit {
      var queue = $0
      queue.repeats =
        switch queue.repeats {
        case .off: .all
        case .all: .one
        case .one: .off
        }
      return queue
    }
  }

  func edit(_ change: (PlayQueue) -> PlayQueue) {
    let new = change(queue)
    if new == queue { return }
    if new.current?.id != queue.current?.id || queue.isEmpty {
      return load(new, play: isPlaying || queue.isEmpty)
    }
    queue = new
    queueChanged()
  }

  /// What was playing at some moment, to go back to it.
  struct Snapshot {
    let queue: PlayQueue
    let position: TimeInterval
  }

  var snapshot: Snapshot { Snapshot(queue: queue, position: position) }

  /// The song playing goes on if it is the same one.
  func restore(_ before: Snapshot) {
    // The ids start again in each queue, so they are not enough to know.
    if let old = before.queue.current, old.id == queue.current?.id, old.song.id == current?.id {
      return edit { _ in before.queue }
    }
    startAnew()
    load(before.queue, at: before.position, play: isPlaying)
  }

  // MARK: - Playing

  private func load(_ new: PlayQueue, at seconds: TimeInterval = 0, play: Bool) {
    guard new.current != nil else { return }
    endListen()
    endTrouble()
    queue = new
    resting = seconds
    isPlaying = play
    plan()
    songStarted(isSounding: false)
    if play { start() } else { player.stop() }
    saveSoon()
  }

  /// Without this, nothing of the song is asked of the server.
  private func start() {
    guard let item = queue.current, let track = track(for: item) else { return }
    if !item.song.isLive { return player.play(track, at: resting) }
    tuning?.cancel()
    tuning = nil
    // Finding the station takes a while.
    player.stop()
    tuning = Task { [weak self] in
      let found = await track.tuned()
      if Task.isCancelled { return }
      self?.player.play(found)
      self?.tuning = nil
    }
    waitForStation()
  }

  private func track(for item: QueueItem) -> Track? {
    let song = item.song
    // A file that has just failed gives way to the server.
    let file = secondChance == song.id ? nil : file(song)
    let stream = file ?? song.stream.flatMap { URL(string: $0) } ?? client?.streamURL(song.id)
    return stream.map {
      Track(
        id: String(item.id), url: $0, suffix: song.suffix, duration: TimeInterval(song.duration),
        volume: song.volume)
    }
  }

  private func following(_ track: Track) -> Track? {
    guard queue.current?.song.isLive == false, let next = planned?.current, !next.song.isLive
    else { return nil }
    return self.track(for: next)
  }

  private func queueChanged() {
    let before = planned?.current
    plan()
    if player.current != nil, planned?.current != before { player.planNext() }
    saveSoon()
  }

  private func plan() {
    queue = queue.goRound(order)
    planned = queue.afterEnd(order)
  }

  private func order(_ songs: [Song]) -> [Int] {
    var random = SystemRandomNumberGenerator()
    return Shuffle.balanced(songs, heard: [:], now: Self.now, using: &random)
  }

  private func happened(_ event: Player.Event) {
    switch event {
    case .advanced:
      guard let planned else { return }
      endListen()
      queue = planned
      resting = 0
      plan()
      songStarted(isSounding: player.isPlaying && !player.isWaiting)
      saveSoon()
    case .ended:
      // Only the connection of a station ends.
      if current?.isLive == true { return reconnect() }
      if let planned, planned.current?.song.isLive == true { return load(planned, play: true) }
      endListen()
      isPlaying = false
      resting = 0
      beating?.cancel()
      songStarted(isSounding: false)
      keepPosition()
    case .failed(let error): failed(error)
    case .sounding(let on):
      listen?.running(on)
      if on { endTrouble() } else { waitForStation() }
      if on { unplayable = 0 }
    }
  }

  // MARK: - Trouble

  private func failed(_ error: any Error) {
    if player.position > 0 { resting = player.position }
    // It is tried again when someone wants to hear it.
    if !isPlaying { return }
    if current?.isLive == true || error.isConnection { return reconnect() }
    guard let current else { return }
    // A song sometimes fails once and works the next time.
    if secondChance != current.id {
      secondChance = current.id
      return start()
    }
    problem = "Couldn't play “\(current.title)”"
    unplayable += 1
    // One bad song is skipped; several in a row mean that something else is wrong.
    if unplayable < Self.mostUnplayable, let new = queue.next(order) {
      load(new, play: true)
    } else {
      pause()
    }
  }

  /// A connection may be lost without anyone saying so. A song asks again by itself for what is
  /// missing, and a station cannot.
  private func waitForStation() {
    guard current?.isLive == true, isPlaying, stalling == nil,
      player.current != nil || tuning != nil
    else { return }
    stalling = Task { [weak self] in
      await Self.awake { try? await Task.sleep(for: Self.longestSilence) }
      if !Task.isCancelled { self?.loseStation() }
    }
  }

  private func loseStation() {
    stalling = nil
    tuning?.cancel()
    tuning = nil
    player.stop()
    if trouble == nil { reconnect() } else { retry() }
  }

  /// Without sound, iOS would suspend the app at once.
  private static func awake(_ work: () async -> Void) async {
    let more = UIApplication.shared.beginBackgroundTask()
    await work()
    UIApplication.shared.endBackgroundTask(more)
  }

  private func reconnect() {
    stalling?.cancel()
    stalling = nil
    if trouble != nil { return }
    trouble = .reconnecting
    trying = Task { [weak self] in
      await Self.awake { await self?.retry(every: Self.retryEvery, for: Self.patience) }
      if Task.isCancelled { return }
      self?.trouble = .offline
      // A server that was down does not say when it is back.
      await self?.retry(every: Self.lookAgainEvery, for: .seconds(Int32.max))
    }
  }

  private func retry(every pause: Duration, for patience: Duration) async {
    let limit = ContinuousClock.now + patience
    while ContinuousClock.now < limit {
      try? await Task.sleep(for: pause)
      if Task.isCancelled { return }
      retry()
    }
  }

  private func retry() {
    if trouble != nil, isPlaying, player.current == nil, tuning == nil { start() }
  }

  private func endTrouble() {
    trouble = nil
    for task in [trying, tuning, stalling] { task?.cancel() }
    (trying, tuning, stalling) = (nil, nil, nil)
  }

  // MARK: - The rest of the iPhone

  private func watch() {
    let center = NotificationCenter.default
    let session = AVAudioSession.sharedInstance()
    watching = [
      Task { [weak self] in
        for await note in center.notifications(
          named: AVAudioSession.interruptionNotification, object: session
        ).map(Interruption.init) { self?.interrupted(note) }
      },
      Task { [weak self] in
        for await isGone in center.notifications(
          named: AVAudioSession.routeChangeNotification, object: session
        ).map(\.isOutputGone) where isGone { self?.pause() }
      },
      Task { [weak self] in
        for await _ in center.notifications(
          named: AVAudioSession.mediaServicesWereResetNotification
        ).map({ _ in }) { self?.audioWasReset() }
      },
      Task { [weak self] in
        for await _ in center.notifications(named: UIApplication.didEnterBackgroundNotification)
          .map({ _ in })
        { self?.keepPosition() }
      },
      Task { [weak self] in
        for await path in NWPathMonitor() where path.status == .satisfied {
          guard let self else { return }
          // The connection of a quiet station was on the network that is gone.
          if self.stalling != nil, self.player.current != nil { self.loseStation() }
          self.retry()
        }
      },
    ]
  }

  private nonisolated struct Interruption {
    let hasBegun: Bool
    let shouldResume: Bool

    init(_ note: Notification) {
      let type = note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt
      let options = note.userInfo?[AVAudioSessionInterruptionOptionKey] as? UInt ?? 0
      hasBegun = type == AVAudioSession.InterruptionType.began.rawValue
      shouldResume = AVAudioSession.InterruptionOptions(rawValue: options).contains(.shouldResume)
    }
  }

  private func interrupted(_ interruption: Interruption) {
    if interruption.hasBegun {
      let wasPlaying = isPlaying
      pause()
      isInterrupted = wasPlaying
    } else {
      if isInterrupted, interruption.shouldResume { resume() }
      isInterrupted = false
    }
  }

  private func audioWasReset() {
    resting = position
    player.rebuild()
    if isPlaying { start() }
  }

  // MARK: - What was heard

  private func songStarted(isSounding: Bool) {
    isAnnounced = false
    listen = current.map { Listen($0, startedAt: Self.now) }
    listen?.running(isSounding)
    if isPlaying { announce() }
  }

  /// Other apps show what is playing now.
  private func announce() {
    guard !isAnnounced, let current else { return }
    isAnnounced = true
    tell(current, at: Self.now, isOver: false)
  }

  private func endListen() {
    guard let listen else { return }
    self.listen = nil
    if listen.isComplete() { tell(listen.song, at: listen.startedAt, isOver: true) }
  }

  private func tell(_ song: Song, at time: Int, isOver: Bool) {
    guard let client else { return }
    // Nothing in the app depends on it.
    Task { try? await client.scrobble(song, time: time, submission: isOver) }
  }

  // MARK: - Saving

  private func saveSoon() {
    saving?.cancel()
    saving = Task {
      try? await Task.sleep(for: Self.calm)
      if Task.isCancelled { return }
      await saved?.write(queue)
      keepPosition()
    }
  }

  private func keepPosition() {
    guard let saved, let id = queue.current?.id else { return }
    let position = position
    Task { await saved.write(position, of: id) }
  }

  private func beat() {
    beating?.cancel()
    beating = Task { [weak self] in
      while !Task.isCancelled {
        try? await Task.sleep(for: Self.keepEvery)
        if !Task.isCancelled { self?.keepPosition() }
      }
    }
  }

  private static var now: Int { Int(Date.now.timeIntervalSince1970 * 1000) }
  private static let startsAgainAfter: TimeInterval = 3
  private static let mostUnplayable = 4
  private static let patience = Duration.seconds(15)
  private static let longestSilence = Duration.seconds(8)
  private static let retryEvery = Duration.seconds(2)
  private static let lookAgainEvery = Duration.seconds(30)
  private static let keepEvery = Duration.seconds(30)
  private static let calm = Duration.milliseconds(400)
}

extension Notification {
  /// The headphones are gone, and nobody wants the music out loud.
  fileprivate nonisolated var isOutputGone: Bool {
    userInfo?[AVAudioSessionRouteChangeReasonKey] as? UInt
      == AVAudioSession.RouteChangeReason.oldDeviceUnavailable.rawValue
  }
}

extension Error {
  /// The song may be fine, but it did not arrive.
  fileprivate var isConnection: Bool {
    var error: NSError? = self as NSError
    while let one = error {
      if one.domain == NSURLErrorDomain { return true }
      error = one.userInfo[NSUnderlyingErrorKey] as? NSError
    }
    return false
  }
}
