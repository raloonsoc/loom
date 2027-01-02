import AVFoundation
import LoomCore

struct Track: Hashable, Sendable {
  let id: String
  var url: URL
  /// The kind of file, like "flac".
  var suffix: String?
  var duration: TimeInterval?
  var volume: Float = 1
  /// It may hold Dolby sound, whatever its name says.
  var isDolby = false
  /// A radio station.
  var isLive = false
  /// It is not the file that the server keeps, but a lighter copy.
  var isConverted = false
  /// The server converts it while it is heard. It cannot jump within what it sends, but it can start
  /// from any second.
  var startsAnywhere = false
  /// The second it starts from.
  var start: TimeInterval = 0

  /// AVFoundation refuses these files when the server gives them a name it does not know, such as
  /// "audio/opus". Told that they are Ogg, it looks at the content instead, so what the server
  /// converts to MP3 plays too. MP4 files are the ones that do not play like this.
  func asset(isPrecise: Bool = false) -> AVURLAsset {
    var options: [String: Any] = [AVURLAssetPreferPreciseDurationAndTimingKey: isPrecise]
    if let suffix, Self.misnamed.contains(suffix.lowercased()) {
      options[AVURLAssetOverrideMIMETypeKey] = "audio/ogg"
    }
    if isDolby { return DolbyLoader.asset(url, options: options) }
    let second = URLQueryItem(name: "timeOffset", value: String(Int(start)))
    return AVURLAsset(url: start > 0 ? url.appending(queryItems: [second]) : url, options: options)
  }

  /// AVFoundation guesses where each second of an Ogg file is, and may miss by many, unless it is asked
  /// to be precise. Then it reads the whole song first.
  var isGuessed: Bool { suffix.map { Self.ogg.contains($0.lowercased()) } ?? false }

  private static let ogg: Set = ["opus", "ogg", "oga"]
  private static let misnamed = ogg.union(["flac"])
}

extension Track {
  /// Many stations give the address of a list. This one has where it is really heard.
  func tuned() async -> Track {
    guard Stations.isList(url.absoluteString) else { return self }
    var track = self
    // Lists of pieces of the sound itself are played as they are.
    if let text = await Self.text(of: url), !text.contains("#EXT-X-"),
      let stream = Stations.firstStream(text),
      let found = URL(string: stream)
    {
      track.url = found
    }
    return track
  }

  /// Only the beginning: it could be music after all.
  @concurrent private static func text(of url: URL) async -> String? {
    guard let (bytes, _) = try? await URLSession.shared.bytes(from: url) else { return nil }
    defer { bytes.task.cancel() }
    var data = Data()
    do {
      for try await byte in bytes {
        data.append(byte)
        if data.count >= longestList { break }
      }
    } catch { return nil }
    return String(decoding: data, as: UTF8.self)
  }

  private nonisolated static let longestList = 64 * 1024
}
