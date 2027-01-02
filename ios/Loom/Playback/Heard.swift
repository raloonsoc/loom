import AVFoundation
import LoomCore

extension Codec {
  /// What really sounds, whatever the server says of the song. Nil if it cannot be known.
  static func heard(in asset: AVURLAsset) async -> Codec? {
    guard
      let track = try? await asset.loadTracks(withMediaType: .audio).first,
      let format = try? await track.load(.formatDescriptions).first
    else { return nil }
    if format.mediaSubType == .enhancedAC3 {
      // An MP4 file says it where it describes its sound, and a loose one where it starts.
      let description = format.extensions[.verbatimISOSampleEntry]?.propertyListRepresentation
      let proof = description as? Data ?? DolbyLoader.start(of: asset) ?? Data()
      return Dolby.isAtmos(proof) ? .dolbyAtmos : .dolbyDigitalPlus
    }
    return Codec(format.mediaSubType)
  }

  private init(_ kind: CMFormatDescription.MediaSubType) {
    self =
      switch kind {
      case .flac: .flac
      case .appleLossless: .alac
      case .linearPCM: .pcm
      case .mpegLayer3: .mp3
      case .mpeg4AAC, .mpeg4AAC_HE, .mpeg4AAC_HE_V2: .aac
      case .opus: .opus
      case .ac3: .dolbyDigital
      case Self.vorbisKind: .vorbis
      default: .other
      }
  }

  /// AVFoundation plays it, but has no name for it.
  private static let vorbisKind = CMFormatDescription.MediaSubType(string: "vorb")
}
