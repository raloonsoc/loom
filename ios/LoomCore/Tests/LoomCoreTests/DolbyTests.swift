import Foundation
import Testing

@testable import LoomCore

/// The same cases as on the desktop.
struct DolbyTests {
  private typealias Field = (value: Int, width: Int)

  private func packed(_ fields: [Field]) -> Data {
    let bits = fields.flatMap { field in
      (0..<field.width).reversed().map { UInt8(field.value >> $0 & 1) }
    }
    return Data(
      stride(from: 0, to: bits.count, by: 8).map { start in
        (0..<8).reduce(0) { $0 << 1 | (start + $1 < bits.count ? bits[start + $1] : 0) }
      })
  }

  /// The box of an MP4 file that says what its Dolby sound has.
  private func box(_ more: [Field]) -> Data {
    let start: [Field] = [
      (768, 13), (0, 3), (0, 2), (16, 5), (0, 2), (0, 3), (7, 3), (1, 1), (0, 3), (0, 4), (0, 1),
    ]
    let inside = packed(start + more)
    return Data([0, 0, 0, UInt8(inside.count + 8)]) + Data("dec3".utf8) + inside
  }

  private func frame(_ more: [Field]) -> Data {
    let start: [Field] = [
      (0x0B77, 16), (0, 2), (0, 3), (1535, 11), (0, 2), (3, 2), (7, 3), (1, 1), (16, 5), (27, 5),
      (0, 1), (1, 1), (1, 2), (2, 3), (2, 3), (4, 3), (4, 3), (1, 1), (10, 5), (0, 1), (0, 1),
      (0, 2), (0, 1), (1, 1), (0, 3), (0, 2), (0, 2), (0, 1), (0, 1),
    ]
    return packed(start + more + [(0, 32)])
  }

  @Test func aFileIsKnownByItsStart() {
    #expect(DolbyFile(Data("\0\0\0\u{20}ftypisom".utf8)) == .mp4)
    #expect(DolbyFile(Data([0x0B, 0x77, 0x05, 0xFF, 0x3F, 0x87])) == .eac3)
    #expect(DolbyFile(Data([0x0B, 0x77, 0x12, 0x34, 0x14, 0x40])) == .ac3)
    #expect(DolbyFile(Data("OggS\0\u{2}\0\0\0\0\0\0".utf8)) == nil)
    #expect(DolbyFile(Data(#"{"subsonic-response""#.utf8)) == nil)
    #expect(DolbyFile(Data([0x0B, 0x77])) == nil)
    #expect(DolbyFile(Data()) == nil)
  }

  @Test func anMP4FileIsAtmosOnlyIfItsBoxSaysSo() {
    let before = Data(repeating: 0, count: 40)
    #expect(Dolby.isAtmos(before + box([(0, 7), (1, 1), (16, 8)]) + before))
    #expect(!Dolby.isAtmos(before + box([(0, 7), (0, 1), (0, 8)]) + before))
    #expect(!Dolby.isAtmos(box([])))
  }

  @Test func aLooseFileIsAtmosOnlyIfItsFirstFrameSaysSo() {
    #expect(Dolby.isAtmos(frame([(1, 1), (1, 6), (0, 7), (1, 1), (16, 8)])))
    #expect(!Dolby.isAtmos(frame([(1, 1), (1, 6), (0, 7), (0, 1), (16, 8)])))
    #expect(!Dolby.isAtmos(frame([(0, 1)])))
  }

  @Test func whatIsNotDolbyIsNotAtmos() {
    #expect(!Dolby.isAtmos(Data()))
    #expect(!Dolby.isAtmos(Data("dec3".utf8)))
    #expect(!Dolby.isAtmos(Data([0xAB, 0xAB, 0xAB, 0xAB]) + Data("dec3".utf8) + Data([0xFF])))
    // Part of a larger one.
    #expect(!Dolby.isAtmos((Data([1, 2]) + frame([(0, 1)])).dropFirst(2)))
  }

  @Test(arguments: [
    ("eac3", nil), ("EC3", nil), ("ac3", "audio/ac3"), ("m4a", "audio/eac3"),
    ("m4a", "audio/vnd.dolby.dd-raw"),
  ])
  func aSongIsDolbyByItsNameOrItsType(suffix: String, type: String?) {
    var song = Song(id: "1")
    song.suffix = suffix
    song.contentType = type
    #expect(song.isDolby)
  }

  @Test func otherSongsAreNotDolby() {
    var song = Song(id: "1")
    #expect(!song.isDolby)
    song.suffix = "m4a"
    song.contentType = "audio/mp4"
    #expect(!song.isDolby)
  }
}
