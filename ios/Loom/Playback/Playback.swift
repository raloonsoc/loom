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
  /// What the server keeps for every app of the account.
  @ObservationIgnored private(set) lazy var shared = SharedQueue { [weak self] in self?.snapshot }
  @ObservationIgnored private let settings: Settings
  @ObservationIgnored private let keepEvery: Duration
  @ObservationIgnored private var client: SubsonicClient?
  @ObservationIgnored private var plays: Plays?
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
  /// The phone is on mobile data.
  @ObservationIgnored private var isExpensive = false
  /// What the server can send of a song that it converts. Nil until it answers.
  @ObservationIgnored private(set) var startsAnywhere: Bool?
  @ObservationIgnored private var quality = 0
  @ObservationIgnored private var unplayable = 0
  @ObservationIgnored private var chance: Chance?
  /// Songs that only play when the server converts them.
  @ObservationIgnored private var undecodable: Set<String> = []

  init(_ settings: Settings, keepEvery: Duration = .seconds(30)) {
    self.settings = settings
    self.keepEvery = keepEvery
    follow(settings)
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
  /// Of the file that is heard. Nil when it is not known, or when a lighter copy is heard instead.
  var fileQuality: String? {
    guard let item = queue.current, let track = player.current ?? track(for: item),
      !track.isConverted
    else { return nil }
    return item.song.quality(heard: player.heard)
  }
  /// Zero when it has none.
  var duration: TimeInterval {
    current?.isLive == true ? 0 : player.duration ?? TimeInterval(current?.duration ?? 0)
  }

  /// How much of the song has played, from 0 to 1. Nil while there is no way to know.
  var part: Double? {
    let whole = duration
    return whole > 0 ? min(max(position / whole, 0), 1) : nil
  }

  // MARK: - Accounts

  /// Brings back what was playing with that account. Nil when nobody is signed in.
  func use(
    _ client: SubsonicClient?, savedIn saved: SavedQueue?, plays: Plays? = nil,
    file: @escaping (Song) -> URL? = { _ in nil }
  ) {
    leave()
    self.file = file
    self.client = client
    self.saved = saved
    self.plays = plays
    shared.use(client, saved)
    askServer()
    guard let saved else { return }
    restoring = Task {
      let old = await saved.read()
      if Task.isCancelled { return }
      if let old, queue.isEmpty { load(old.queue, at: old.position, play: false) }
      if !isPlaying { shared.ask() }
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
    plays = nil
    startsAnywhere = nil
    chance = nil
    undecodable = []
  }

  private func askServer() {
    guard startsAnywhere == nil, let client else { return }
    Task { [weak self] in
      guard let answer = try? await client.canStartAnywhere(), let self, self.client === client
      else { return }
      startsAnywhere = answer
      // What follows may have been asked for already.
      if quality > 0, player.current != nil { player.planNext() }
    }
  }

  // MARK: - Settings

  private func follow(_ settings: Settings) {
    player.crossfade = TimeInterval(settings.crossfade)
    player.levelsVolume = settings.levelsVolume
    let quality = isExpensive ? settings.mobileQuality : settings.wifiQuality
    if quality == self.quality { return }
    self.quality = quality
    // The song playing goes on as it is.
    if player.current != nil { player.planNext() }
  }

  // MARK: - Orders

  func play(_ songs: [Song], from start: Int = 0, source: String? = nil) {
    if songs.isEmpty { return }
    var new = PlayQueue(songs, start: start, source: source, repeats: queue.repeats)
    if queue.isShuffled { new = new.shuffle(order) }
    replace(new, came: .chosen)
  }

  func shuffle(_ songs: [Song], source: String? = nil) {
    if songs.isEmpty { return }
    replace(PlayQueue(shuffling: songs, source: source, repeats: queue.repeats, order: order))
  }

  func jump(to id: Int) { load(anew: queue.jump(to: id), came: .chosen) }

  private func replace(_ new: PlayQueue, came: Came = .next) {
    let old = snapshot
    load(anew: new, came: came)
    if old.queue.pendingManual > 0 { onLoss?(old) }
  }

  private func load(anew new: PlayQueue, came: Came) {
    startAnew()
    load(new, play: true, came: came)
  }

  /// Asked for by hand, so songs that failed before are tried again.
  private func startAnew() {
    unplayable = 0
    chance = nil
    isInterrupted = false
  }

  func toggle() { if isPlaying { pause() } else { resume() } }

  func resume() {
    guard current != nil else { return }
    startAnew()
    isPlaying = true
    if player.current == nil { start() } else { player.resume() }
    announce()
    playingStarted()
  }

  func pause() {
    // The headphones may go while nothing plays, and then nobody has used this queue.
    let wasPlaying = isPlaying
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
    if wasPlaying { shared.save() }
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
    if let new = queue.next(order) { load(new, play: isPlaying, left: .skipped) }
  }

  func previous() {
    if let new = queue.previous(), position < Self.startsAgainAfter || current?.isLive == true {
      listen?.notRestarted()
      load(new, play: isPlaying, came: .back)
    } else {
      if position >= Self.wellHeard { listen?.restarted() }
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

  /// How a song that has failed is asked for again.
  private struct Chance {
    let song: String
    let isConverted: Bool
    let isLast: Bool
  }

  /// What was playing at some moment, to go back to it.
  nonisolated struct Snapshot: Codable {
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
    load(before.queue, at: before.position, play: isPlaying, came: .chosen)
  }

  /// Goes on with what another app left, and sets aside what was here.
  func continueOffer() {
    if let other = shared.accept() { takeUp(other) }
  }

  func returnToParked() {
    if let own = shared.takeBack() { takeUp(own) }
  }

  private func takeUp(_ other: Snapshot) {
    startAnew()
    load(other.queue, at: other.position, play: true)
  }

  // MARK: - Playing

  private func load(
    _ new: PlayQueue, at seconds: TimeInterval = 0, play: Bool, came: Came = .next,
    left: Left = .changed
  ) {
    guard new.current != nil else { return }
    endListen(left)
    endTrouble()
    queue = new
    resting = seconds
    isPlaying = play
    plan()
    songStarted(isSounding: false, came: came)
    if play {
      start()
      playingStarted()
    } else {
      player.stop()
    }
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

  private func track(for item: QueueItem) -> Track? { track(of: item.song, id: item.id) }

  /// A song to be heard, at the quality that was chosen.
  func track(of song: Song, id: Int = 0) -> Track? {
    let chance = chance?.song == song.id ? chance : nil
    let isConverted = chance?.isConverted ?? undecodable.contains(song.id)
    let file = isConverted || chance != nil ? nil : file(song)
    let kbps =
      isConverted
      ? min(quality > 0 ? quality : .max, Self.convertedKbps)
      : file == nil && chance == nil ? conversion(of: song) : nil
    let stream =
      file ?? song.stream.flatMap { URL(string: $0) }
      ?? kbps.flatMap { client?.streamURL(song.id, kbps: $0) } ?? client?.streamURL(song.id)
    return stream.map {
      Track(
        id: String(id), url: $0, suffix: kbps == nil ? song.suffix : "opus",
        duration: TimeInterval(song.duration), volume: song.volume,
        isDolby: kbps == nil && song.isDolby, isLive: song.isLive, isConverted: kbps != nil,
        startsAnywhere: kbps != nil && startsAnywhere == true)
    }
  }

  /// Nil when the original is small enough.
  private func conversion(of song: Song) -> Int? {
    guard quality > 0, song.isMusic, song.kbps ?? .max > quality else { return nil }
    return quality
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
    if !settings.balancesShuffle { return Shuffle.pure(songs, using: &random) }
    return Shuffle.balanced(songs, heard: plays?.heard ?? [:], now: Self.now, using: &random)
  }

  private func happened(_ event: Player.Event) {
    switch event {
    case .advanced:
      guard let planned else { return }
      endListen(.finished)
      queue = planned
      resting = 0
      plan()
      songStarted(isSounding: player.isPlaying && !player.isWaiting)
      saveSoon()
    case .ended:
      // Only the connection of a station ends.
      if current?.isLive == true { return reconnect() }
      if let planned, planned.current?.song.isLive == true {
        return load(planned, play: true, left: .finished)
      }
      endListen(.finished)
      isPlaying = false
      resting = 0
      beating?.cancel()
      songStarted(isSounding: false)
      keepPosition()
      shared.save()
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
    if current?.isLive == true { return reconnect() }
    guard let current else { return }
    // A server that cannot convert says so, and waiting for it would be for nothing.
    let isRefused = error.isAnswer && track(of: current)?.isConverted == true
    if error.isConnection, !isRefused { return reconnect() }
    if let next = nextChance(for: current) {
      chance = next
      if next.isConverted { undecodable.insert(current.id) }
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

  /// A song sometimes fails once and works the next time. If the original of the server fails too, the
  /// phone may not know how to play it, and the server is asked for something that it does.
  private func nextChance(for song: Song) -> Chance? {
    guard let chance, chance.song == song.id else {
      let wasConverted = track(of: song)?.isConverted == true
      return Chance(song: song.id, isConverted: false, isLast: wasConverted)
    }
    return chance.isLast ? nil : Chance(song: song.id, isConverted: true, isLast: true)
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
      await Self.awake {
        guard let patience = self?.settings.patience else { return }
        await self?.retry(every: Self.retryEvery, for: .seconds(patience))
      }
      if Task.isCancelled || self?.skipToFile() == true { return }
      self?.trouble = .offline
      // A server that was down does not say when it is back.
      await self?.retry(every: Self.lookAgainEvery, for: .seconds(Int32.max))
    }
  }

  /// Goes on with the next song if it is on the phone.
  private func skipToFile() -> Bool {
    guard settings.skipsWhenOffline, isPlaying, let planned, let next = planned.current,
      next.id != queue.current?.id, file(next.song) != nil
    else { return false }
    load(planned, play: true)
    return true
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
        for await _ in center.notifications(named: UIApplication.willEnterForegroundNotification)
          .map({ _ in })
        {
          await self?.restoring?.value
          if self?.isPlaying == false { self?.shared.ask() }
        }
      },
      Task { [weak self] in
        for await path in NWPathMonitor() where path.status == .satisfied {
          guard let self else { return }
          self.isExpensive = path.isExpensive
          self.follow(self.settings)
          self.askServer()
          // The connection of a quiet station was on the network that is gone.
          if self.stalling != nil, self.player.current != nil { self.loseStation() }
          self.retry()
        }
      },
      Task { [weak self, settings] in
        let changes = Observations {
          Followed(
            crossfade: settings.crossfade, levelsVolume: settings.levelsVolume,
            wifiQuality: settings.wifiQuality, mobileQuality: settings.mobileQuality)
        }
        for await _ in changes { self?.follow(settings) }
      },
    ]
  }

  private nonisolated struct Followed {
    let crossfade: Int
    let levelsVolume: Bool
    let wifiQuality: Int
    let mobileQuality: Int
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

  private func songStarted(isSounding: Bool, came: Came = .next) {
    isAnnounced = false
    listen = current.map { Listen($0, startedAt: Self.now, came: came) }
    listen?.running(isSounding)
    if isPlaying { announce() }
  }

  /// Other apps show what is playing now.
  private func announce() {
    guard !isAnnounced, let current else { return }
    isAnnounced = true
    tell(current, at: Self.now, isOver: false)
  }

  private func endListen(_ left: Left = .changed) {
    guard let listen else { return }
    self.listen = nil
    guard let play = listen.record(left), !listen.song.isLive else { return }
    // The server hears of an episode, but the history is about music.
    if listen.song.isMusic {
      Task { [plays] in await plays?.record(play) }
    } else if play.done {
      tell(listen.song, at: listen.startedAt, isOver: true)
    }
  }

  private func tell(_ song: Song, at time: Int, isOver: Bool) {
    guard let client else { return }
    // Nothing in the app depends on it.
    Task { try? await client.scrobble(song, time: time, submission: isOver) }
  }

  // MARK: - Saving

  private func playingStarted() {
    shared.playingStarted()
    beat()
  }

  private func saveSoon() {
    if isPlaying { shared.saveSoon() }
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
    beating = Task { [weak self, keepEvery] in
      var beats = 0
      while !Task.isCancelled {
        try? await Task.sleep(for: keepEvery)
        if Task.isCancelled { return }
        beats += 1
        self?.keepPosition()
        // Using the network that often would wake up the radio of the phone for nothing.
        if beats.isMultiple(of: Self.beatsPerShare) {
          self?.shared.save()
        } else {
          self?.shared.markUse()
        }
      }
    }
  }

  private static var now: Int { Int(Date.now.timeIntervalSince1970 * 1000) }
  private static let startsAgainAfter: TimeInterval = 3
  /// Going back to the start after this is wanting to hear it again.
  private static let wellHeard: TimeInterval = 20
  private static let mostUnplayable = 4
  /// Of what is asked of the server when the phone cannot play the original.
  private static let convertedKbps = 256
  private static let longestSilence = Duration.seconds(8)
  private static let retryEvery = Duration.seconds(2)
  private static let lookAgainEvery = Duration.seconds(30)
  private static let beatsPerShare = 10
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
  fileprivate var isConnection: Bool { connectionCode != nil }

  /// The server was there, and said no.
  fileprivate var isAnswer: Bool {
    let answers = [
      NSURLErrorFileDoesNotExist, NSURLErrorResourceUnavailable, NSURLErrorBadServerResponse,
    ]
    return connectionCode.map(answers.contains) ?? false
  }

  private var connectionCode: Int? {
    var error: NSError? = self as NSError
    while let one = error {
      if one.domain == NSURLErrorDomain { return one.code }
      error = one.userInfo[NSUnderlyingErrorKey] as? NSError
    }
    return nil
  }
}
