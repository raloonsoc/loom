import Foundation

/// What the server has read about an artist, from the services it asks.
public struct ArtistInfo: Codable, Equatable, Sendable {
  public var text: String?
  public var similar: [Artist] = []

  public init(text: String? = nil, similar: [Artist] = []) {
    self.text = text
    self.similar = similar
  }
}

public enum Release: Sendable {
  case album, ep, single
}

extension Album {
  public var release: Release {
    let types = releaseTypes.map { $0.lowercased() }
    if types.contains("ep") { return .ep }
    return types.contains("single") ? .single : .album
  }
}

extension Artist {
  /// Those without a year go last, and those of the same year stay as the server has them.
  public var newestFirst: [Album] {
    albums.enumerated().sorted { a, b in
      let years = (a.element.year ?? 0, b.element.year ?? 0)
      return years.0 == years.1 ? a.offset < b.offset : years.0 > years.1
    }.map(\.element)
  }

  public var picture: String? { coverArt ?? newestFirst.lazy.compactMap(\.coverArt).first }
}

private let tag = Pattern("<[^>]*>")
private let entity = Pattern("&(#?[a-zA-Z0-9]{1,9});")
private let blank = Pattern(#"\s+"#)
private let lastFmLink = "Read more on Last.fm"
private let namedEntities: [String: Character] = [
  "amp": "&", "lt": "<", "gt": ">", "quot": "\"", "apos": "'", "nbsp": " ", "ndash": "–",
  "mdash": "—", "hellip": "…", "eacute": "é",
]

func plainText(_ html: String) -> String {
  let bare = tag.split(html).joined(separator: " ")
  var text = ""
  var end = bare.startIndex
  for range in entity.ranges(in: bare) {
    text += bare[end..<range.lowerBound]
    let name = bare[range].dropFirst().dropLast()
    text += character(String(name)).map(String.init) ?? String(bare[range])
    end = range.upperBound
  }
  text += bare[end...]
  let words = blank.split(text.trimmed).joined(separator: " ")
  return (words.hasSuffix(lastFmLink) ? String(words.dropLast(lastFmLink.count)) : words).trimmed
}

private func character(_ name: String) -> Character? {
  guard name.hasPrefix("#") else { return namedEntities[name] }
  let number = name.dropFirst()
  let isHex = number.first == "x" || number.first == "X"
  let code = isHex ? UInt32(number.dropFirst(), radix: 16) : UInt32(number)
  return code.flatMap(Unicode.Scalar.init).map(Character.init)
}
