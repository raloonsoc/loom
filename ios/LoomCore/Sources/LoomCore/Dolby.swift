import Foundation

/// What a file with Dolby sound really is. Its name and the type that a server gives may be of another.
public enum DolbyFile: Sendable {
  case mp4, eac3, ac3

  /// Nil if it is something else.
  public init?(_ start: Data) {
    let start = [UInt8](start.prefix(Self.startLength))
    guard start.count > 5 else { return nil }
    if start.dropFirst(4).starts(with: "ftyp".utf8) {
      self = .mp4
    } else if start.starts(with: [0x0B, 0x77]) {
      self = start[5] >> 3 > 8 ? .eac3 : .ac3
    } else {
      return nil
    }
  }

  private static let startLength = 8
}

public enum Dolby {
  /// Whether `bytes` prove that the sound has places of its own, and not only channels. They are the
  /// start of a loose file, or the part of an MP4 file that describes its sound.
  public static func isAtmos(_ bytes: Data) -> Bool {
    let bytes = [UInt8](bytes)
    do {
      if DolbyFile(Data(bytes)) == .eac3 { return try isAtmos(frame: Bits(bytes)) }
      guard let box = box(in: bytes) else { return false }
      return try isAtmos(box: Bits(box))
    } catch {
      return false
    }
  }

  /// What is inside the box "dec3".
  private static func box(in bytes: [UInt8]) -> [UInt8]? {
    let name = Array("dec3".utf8)
    for start in bytes.indices.dropFirst(4) where bytes[start...].starts(with: name) {
      let size = bytes[start - 4..<start].reduce(0) { $0 << 8 | Int($1) }
      let end = start - 4 + size
      if size >= 8, size <= 64, end <= bytes.count { return Array(bytes[start + 4..<end]) }
    }
    return nil
  }

  private static func isAtmos(box bits: Bits) throws -> Bool {
    var bits = bits
    try bits.skip(13)
    for _ in 0...(try bits.read(3)) {
      try bits.skip(19)
      try bits.skip(try bits.read(4) > 0 ? 9 : 1)
    }
    try bits.skip(7)
    return try bits.flag()
  }

  /// The flag is at the end of a header where almost everything is optional.
  private static func isAtmos(frame bits: Bits) throws -> Bool {
    var bits = bits
    try bits.skip(16)
    let kind = try bits.read(2)
    try bits.skip(14)
    let rate = try bits.read(2)
    let second = try bits.read(2)
    let blocks = rate == 3 ? 6 : [1, 2, 3, 6][second]
    let channels = try bits.read(3)
    let hasBass = try bits.flag()
    try bits.skip(10)
    try bits.skipOptional(8)
    if channels == 0 {
      try bits.skip(5)
      try bits.skipOptional(8)
    }
    if kind == 1 { try bits.skipOptional(16) }
    if try bits.flag() {
      try skipMix(&bits, kind: kind, blocks: blocks, channels: channels, hasBass: hasBass)
    }
    if try bits.flag() { try skipNotes(&bits, rate: rate, channels: channels) }
    if kind == 0, blocks != 6 { try bits.skip(1) }
    if kind == 2 {
      let isWhole = try blocks == 6 || bits.flag()
      if isWhole { try bits.skip(6) }
    }
    guard try bits.flag() else { return false }
    try bits.skip(6)
    return try bits.read(8) == 1
  }

  /// How to mix its channels into fewer.
  private static func skipMix(
    _ bits: inout Bits, kind: Int, blocks: Int, channels: Int, hasBass: Bool
  ) throws {
    if channels > 2 { try bits.skip(2) }
    if channels > 2, channels & 1 != 0 { try bits.skip(6) }
    if channels & 4 != 0 { try bits.skip(6) }
    if hasBass { try bits.skipOptional(5) }
    guard kind == 0 else { return }
    try bits.skipOptional(6)
    if channels == 0 { try bits.skipOptional(6) }
    try bits.skipOptional(6)
    switch try bits.read(2) {
    case 1: try bits.skip(5)
    case 2: try bits.skip(12)
    case 3: try bits.skip((try bits.read(5) + 2) * 8)
    default: break
    }
    if channels < 2 { try bits.skipOptional(14) }
    if channels == 0 { try bits.skipOptional(14) }
    guard try bits.flag() else { return }
    if blocks == 1 { return try bits.skip(5) }
    for _ in 0..<blocks { try bits.skipOptional(5) }
  }

  private static func skipNotes(_ bits: inout Bits, rate: Int, channels: Int) throws {
    try bits.skip(5)
    if channels == 2 { try bits.skip(4) }
    if channels >= 6 { try bits.skip(2) }
    try bits.skipOptional(8)
    if channels == 0 { try bits.skipOptional(8) }
    if rate < 3 { try bits.skip(1) }
  }
}

private struct Bits {
  struct Missing: Error {}

  private let bytes: [UInt8]
  private var position = 0

  init(_ bytes: [UInt8]) { self.bytes = bytes }

  mutating func read(_ count: Int) throws -> Int {
    guard position + count <= bytes.count * 8 else { throw Missing() }
    defer { position += count }
    return (position..<position + count).reduce(0) {
      $0 << 1 | Int(bytes[$1 / 8] >> (7 - $1 % 8) & 1)
    }
  }

  mutating func flag() throws -> Bool { try read(1) == 1 }

  mutating func skip(_ count: Int) throws {
    guard position + count <= bytes.count * 8 else { throw Missing() }
    position += count
  }

  /// A bit says whether the rest is there.
  mutating func skipOptional(_ count: Int) throws { if try flag() { try skip(count) } }
}

extension Song {
  /// It may not say so, as in an M4A file of a server that only looks at its name.
  public var isDolby: Bool {
    let type = contentType?.lowercased() ?? ""
    return ["ac3", "eac3", "ec3"].contains(suffix?.lowercased()) || type.contains("ac3")
      || type.contains("dolby")
  }
}
