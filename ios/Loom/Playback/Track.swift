import AVFoundation

struct Track: Hashable, Sendable {
  let id: String
  let url: URL
  /// The kind of file, like "flac".
  var suffix: String?
  var duration: TimeInterval?
  var volume: Float = 1

  /// AVFoundation refuses these files when the server gives them a name it does not know, such as
  /// "audio/opus". Told that they are Ogg, it looks at the content instead, so what the server
  /// converts to MP3 plays too. MP4 files are the ones that do not play like this.
  func asset(isPrecise: Bool = false) -> AVURLAsset {
    var options: [String: Any] = [AVURLAssetPreferPreciseDurationAndTimingKey: isPrecise]
    if let suffix, Self.misnamed.contains(suffix.lowercased()) {
      options[AVURLAssetOverrideMIMETypeKey] = "audio/ogg"
    }
    return AVURLAsset(url: url, options: options)
  }

  /// AVFoundation guesses where each second of an Ogg file is, and may miss by many, unless it is asked
  /// to be precise. Then it reads the whole song first.
  var isGuessed: Bool { suffix.map { Self.ogg.contains($0.lowercased()) } ?? false }

  private static let ogg: Set = ["opus", "ogg", "oga"]
  private static let misnamed = ogg.union(["flac"])
}
