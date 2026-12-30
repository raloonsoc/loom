import LoomCore
import MediaPlayer

/// The controls of the lock screen, Control Center and the headphones.
final class NowPlaying {
  private struct Shown: Equatable {
    var item: QueueItem?
    var isPlaying: Bool
    var isWaiting: Bool
    var jumps: Int
  }

  private let playback: Playback
  private let covers: Covers
  private var watching: Task<Void, Never>?
  private var artwork: (cover: String, image: MPMediaItemArtwork)?

  init(_ playback: Playback, _ covers: Covers) {
    self.playback = playback
    self.covers = covers
    let center = MPRemoteCommandCenter.shared()
    obey(center.playCommand) { $0.resume() }
    obey(center.pauseCommand) { $0.pause() }
    obey(center.togglePlayPauseCommand) { $0.toggle() }
    obey(center.nextTrackCommand) { $0.next() }
    obey(center.previousTrackCommand) { $0.previous() }
    center.changePlaybackPositionCommand.addTarget { @Sendable [weak playback] event in
      guard let event = event as? MPChangePlaybackPositionCommandEvent else {
        return .commandFailed
      }
      let seconds = event.positionTime
      Task { @MainActor in playback?.seek(to: seconds) }
      return .success
    }
    // Views do not hear of changes while the screen is off, and this does.
    watching = Task { [weak self] in
      let changes = Observations {
        Shown(
          item: playback.queue.current, isPlaying: playback.isPlaying,
          isWaiting: playback.isWaiting, jumps: playback.jumps)
      }
      for await shown in changes { self?.show(shown) }
    }
  }

  isolated deinit { watching?.cancel() }

  private func obey(
    _ command: MPRemoteCommand, _ act: @escaping @MainActor @Sendable (Playback) -> Void
  ) {
    command.addTarget { @Sendable [weak playback] _ in
      Task { @MainActor in
        if let playback { act(playback) }
      }
      return .success
    }
  }

  private func show(_ shown: Shown) {
    let center = MPNowPlayingInfoCenter.default()
    guard let song = shown.item?.song else {
      center.nowPlayingInfo = nil
      return
    }
    MPRemoteCommandCenter.shared().changePlaybackPositionCommand.isEnabled = !song.isLive
    var info: [String: Any] = [
      MPMediaItemPropertyTitle: song.title,
      MPMediaItemPropertyArtist: song.subtitle,
      MPNowPlayingInfoPropertyMediaType: MPNowPlayingInfoMediaType.audio.rawValue,
      MPNowPlayingInfoPropertyIsLiveStream: song.isLive,
      MPNowPlayingInfoPropertyElapsedPlaybackTime: playback.position,
      MPNowPlayingInfoPropertyPlaybackRate: shown.isPlaying && !shown.isWaiting ? 1.0 : 0.0,
    ]
    info[MPMediaItemPropertyAlbumTitle] = song.album
    if playback.duration > 0 { info[MPMediaItemPropertyPlaybackDuration] = playback.duration }
    if let artwork, artwork.cover == song.coverArt {
      info[MPMediaItemPropertyArtwork] = artwork.image
    }
    center.nowPlayingInfo = info
    if let cover = song.coverArt, artwork?.cover != cover { Task { await add(cover) } }
  }

  private func add(_ cover: String) async {
    guard let image = await covers.image(cover, .large),
      playback.current?.coverArt == cover, artwork?.cover != cover
    else { return }
    let picture = MPMediaItemArtwork(boundsSize: image.size) { @Sendable _ in image }
    artwork = (cover, picture)
    MPNowPlayingInfoCenter.default().nowPlayingInfo?[MPMediaItemPropertyArtwork] = picture
  }
}
