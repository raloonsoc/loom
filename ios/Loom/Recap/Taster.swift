import AVFoundation
import LoomCore

/// Plays a bit of some songs, one after another, instead of what was playing.
final class Taster {
  private let playback: Playback
  private let player = AVPlayer()
  private let wasPlaying: Bool
  private var song: String?
  private var change: Task<Void, Never>?

  init(_ playback: Playback) {
    self.playback = playback
    wasPlaying = playback.isPlaying
    playback.pause()
  }

  isolated deinit { change?.cancel() }

  /// From well into the song, where it has already taken off.
  func play(_ new: Song) {
    if new.id == song { return }
    song = new.id
    let before = change
    before?.cancel()
    change = Task { [player, playback] in
      await before?.value
      await Self.glide(player, to: 0, in: 0.25)
      guard !Task.isCancelled, var track = playback.track(of: new) else { return }
      let start = Double(new.duration) * 0.3
      if track.startsAnywhere { track.start = start.rounded(.down) }
      let item = AVPlayerItem(asset: track.asset())
      player.replaceCurrentItem(with: item)
      if !track.startsAnywhere {
        _ = await player.seek(to: CMTime(seconds: start, preferredTimescale: 1000))
      }
      if Task.isCancelled { return }
      player.play()
      // Without the song, silence.
      while player.timeControlStatus != .playing, item.status != .failed, !Task.isCancelled {
        try? await Task.sleep(for: .milliseconds(50))
      }
      await Self.glide(player, to: playback.player.volume(of: track), in: 0.7)
    }
  }

  private static func glide(_ player: AVPlayer, to volume: Float, in seconds: Double) async {
    let start = player.volume
    let steps = Int(seconds / 0.025)
    for step in 1...steps {
      if Task.isCancelled || start == volume { return }
      player.volume = start + (volume - start) * Float(step) / Float(steps)
      try? await Task.sleep(for: .milliseconds(25))
    }
  }

  func pause() { player.pause() }

  func resume() { if player.currentItem != nil { player.play() } }

  func close() {
    change?.cancel()
    player.replaceCurrentItem(with: nil)
    if wasPlaying { playback.resume() }
  }
}
