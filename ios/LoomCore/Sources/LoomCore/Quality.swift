import Foundation

/// How the sound of a song is stored.
public enum Codec: CaseIterable, Sendable {
  case flac, alac, pcm, mp3, aac, vorbis, opus
  case dolbyDigital, dolbyDigitalPlus, dolbyAtmos
  /// Any that Loom has no name for.
  case other

  private var label: String {
    switch self {
    case .flac: "FLAC"
    case .alac: "ALAC"
    case .pcm: "PCM"
    case .mp3: "MP3"
    case .aac: "AAC"
    case .vorbis: "Vorbis"
    case .opus: "Opus"
    case .dolbyDigital: "Dolby Digital"
    case .dolbyDigitalPlus: "Dolby Digital Plus"
    case .dolbyAtmos: "Dolby Atmos"
    case .other: ""
    }
  }

  private var suffixes: Set<String> {
    switch self {
    case .flac: ["flac"]
    case .alac: ["alac", "m4a", "mp4"]
    case .pcm: ["wav", "aif", "aiff"]
    case .mp3: ["mp3"]
    case .aac: ["aac", "m4a", "mp4"]
    case .vorbis: ["ogg", "oga"]
    case .opus: ["opus", "ogg", "oga"]
    case .dolbyDigital: ["ac3", "m4a", "mp4"]
    case .dolbyDigitalPlus, .dolbyAtmos: ["eac3", "ec3", "m4a", "mp4"]
    case .other: []
    }
  }

  private var isLossless: Bool { [.flac, .alac, .pcm].contains(self) }

  fileprivate func isIn(_ suffix: String) -> Bool { suffixes.contains(suffix) }

  fileprivate func quality(of song: Song) -> String {
    // Its name says it all.
    if self == .dolbyAtmos { return label }
    let details =
      isLossless
      ? [song.bitDepth.known.map { "\($0)-bit" }, song.samplingRate.known.map(Self.kilohertz)]
      : [song.bitRate.known.map { "\($0) kbps" }]
    return ([label] + details.compactMap(\.self)).joined(separator: " · ")
  }

  private static func kilohertz(_ rate: Int) -> String {
    let tenths = rate % 1000 / 100
    return tenths == 0 ? "\(rate / 1000) kHz" : "\(rate / 1000).\(tenths) kHz"
  }
}

extension Song {
  /// The quality of its file, in the words of the desktop. `heard` is what sounds, once it is known: if
  /// it is not what the file holds, the server has turned the song into something else and nothing true
  /// can be said.
  public func quality(heard: Codec?) -> String? {
    guard !isLive, let suffix = suffix?.lowercased() else { return nil }
    let codecs = Codec.allCases.filter { $0.isIn(suffix) && (heard == nil || heard == $0) }
    return codecs.count == 1 ? codecs[0].quality(of: self) : nil
  }
}

extension Int? {
  /// Some servers write zero for what they do not know.
  fileprivate var known: Int? { flatMap { $0 > 0 ? $0 : nil } }
}
