import Testing

@testable import LoomCore

/// The same cases as on Android.
struct QualityTests {
  private func song(
    _ suffix: String?, depth: Int? = nil, rate: Int? = nil, kbps: Int? = nil
  ) -> Song {
    var song = Song(id: "1")
    song.suffix = suffix
    song.bitDepth = depth
    song.samplingRate = rate
    song.bitRate = kbps
    return song
  }

  private var flac: Song { song("flac", depth: 24, rate: 96_000, kbps: 2_800) }

  @Test func aSongWithoutLossSaysItsDepthAndItsRate() {
    #expect(flac.quality(heard: .flac) == "FLAC · 24-bit · 96 kHz")
    let cd = song("flac", depth: 16, rate: 44_100, kbps: 900)
    #expect(cd.quality(heard: .flac) == "FLAC · 16-bit · 44.1 kHz")
  }

  @Test func anyOtherSaysHowMuchItTakes() {
    let mp3 = song("mp3", depth: 16, rate: 44_100, kbps: 320)
    #expect(mp3.quality(heard: .mp3) == "MP3 · 320 kbps")
    #expect(song("OPUS", kbps: 160).quality(heard: .opus) == "Opus · 160 kbps")
  }

  @Test func whatTheServerDoesNotSayIsLeftOut() {
    #expect(song("flac", depth: 0).quality(heard: .flac) == "FLAC")
    #expect(song("mp3", kbps: 0).quality(heard: .mp3) == "MP3")
    #expect(song(nil, depth: 24).quality(heard: .flac) == nil)
    #expect(song("xyz", depth: 24).quality(heard: .flac) == nil)
  }

  @Test(arguments: [Codec.opus, .mp3, .other])
  func aSongThatTheServerTurnsIntoSomethingElseSaysNothing(heard: Codec) {
    #expect(flac.quality(heard: heard) == nil)
  }

  @Test func beforeItSoundsTheFileIsDescribedUnlessItCouldHoldSeveralKinds() {
    #expect(flac.quality(heard: nil) == "FLAC · 24-bit · 96 kHz")
    #expect(song("m4a", kbps: 256).quality(heard: nil) == nil)
  }

  @Test func whatSoundsTellsApartTheKindsThatShareAFile() {
    let file = song("m4a", depth: 24, rate: 48_000, kbps: 256)
    #expect(file.quality(heard: .aac) == "AAC · 256 kbps")
    #expect(file.quality(heard: .alac) == "ALAC · 24-bit · 48 kHz")
  }

  @Test func onlyWhatSoundsProvesThatASongIsAtmos() {
    let file = song("eac3", depth: 0, rate: 48_000, kbps: 787)
    #expect(file.quality(heard: nil) == nil)
    #expect(file.quality(heard: .dolbyAtmos) == "Dolby Atmos")
    #expect(file.quality(heard: .dolbyDigitalPlus) == "Dolby Digital Plus · 787 kbps")
    #expect(song("m4a", kbps: 787).quality(heard: .dolbyAtmos) == "Dolby Atmos")
    #expect(song("ac3", kbps: 640).quality(heard: .dolbyDigital) == "Dolby Digital · 640 kbps")
  }

  @Test func aRadioStationHasNone() {
    var station = flac
    station.stream = "https://radio.example/live"
    #expect(station.quality(heard: .flac) == nil)
  }
}
