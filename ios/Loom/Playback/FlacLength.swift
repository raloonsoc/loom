import AVFoundation

/// AVFoundation adds silence to the end of some FLAC files, about a tenth of a second, so the song that
/// follows one cannot wait for its player to finish. The real length is in the file, but it is only
/// used when asked for.
enum FlacLength {
  /// Nothing if the song is not FLAC.
  static func read(_ asset: AVURLAsset) async -> TimeInterval? {
    guard
      let track = try? await asset.loadTracks(withMediaType: .audio).first,
      let format = try? await track.load(.formatDescriptions).first,
      format.mediaSubType == .flac
    else { return nil }
    let precise = AVURLAsset(
      url: asset.url, options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
    guard let length = try? await precise.load(.duration), length.isNumeric else { return nil }
    return length.seconds
  }
}
