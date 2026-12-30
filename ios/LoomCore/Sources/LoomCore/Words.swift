import Foundation

/// Finds the same in a text as the expressions of the Android app do. `Regex` cannot be shared between threads.
struct Pattern: Sendable {
  private let expression: NSRegularExpression

  /// Only for expressions written in the code, which are right or fail the first time they are used.
  init(_ pattern: String) {
    expression = try! NSRegularExpression(pattern: pattern, options: .caseInsensitive)
  }

  func replaced(in text: String) -> String {
    expression.stringByReplacingMatches(
      in: text, range: NSRange(text.startIndex..., in: text), withTemplate: "")
  }

  /// The whole of each match and then its groups, empty when they are not there.
  func matches(in text: String) -> [[String]] {
    expression.matches(in: text, range: NSRange(text.startIndex..., in: text)).map { match in
      (0..<match.numberOfRanges).map { group in
        Range(match.range(at: group), in: text).map { String(text[$0]) } ?? ""
      }
    }
  }

  func ranges(in text: String) -> [Range<String.Index>] {
    expression.matches(in: text, range: NSRange(text.startIndex..., in: text))
      .compactMap { Range($0.range, in: text) }
  }

  func split(_ text: String) -> [String] {
    var parts: [String] = []
    var start = text.startIndex
    for range in ranges(in: text) {
      parts.append(String(text[start..<range.lowerBound]))
      start = range.upperBound
    }
    return parts + [String(text[start...])]
  }
}

/// The words of a text without accents, capitals or punctuation: "A$AP Rocky" is "asap rocky".
func words(_ text: String) -> [String] {
  let letters = plain(text)
  var words: [String] = []
  var word = String.UnicodeScalarView()
  var i = 0
  while i < letters.count {
    if letters[i].isWord {
      // Initials are one word: "M.I.A." is "mia".
      var end = i
      if word.isEmpty {
        while end + 1 < letters.count, letters[end].properties.isAlphabetic, letters[end + 1] == "."
        {
          end += 2
        }
      }
      if end - i >= 4 {
        for letter in stride(from: i, to: end, by: 2) { word.append(letters[letter]) }
        i = end
        continue
      }
      word.append(letters[i])
    } else if !word.isEmpty {
      words.append(String(word))
      word = .init()
    }
    i += 1
  }
  if !word.isEmpty { words.append(String(word)) }
  return words
}

private func plain(_ text: String) -> [Unicode.Scalar] {
  let isPlain = text.utf8.allSatisfy { $0 < 0x80 }
  let text = (isPlain ? text : text.decomposedStringWithCompatibilityMapping).lowercased()
  var letters: [Unicode.Scalar] = []
  letters.reserveCapacity(text.utf8.count)
  for letter in text.unicodeScalars {
    switch letter {
    case "$": letters.append("s")
    case "ß": letters += ["s", "s"]
    case "ø": letters.append("o")
    case "ł": letters.append("l")
    case "æ": letters += ["a", "e"]
    case "'", "’", "‘", "`", "´", "′": continue
    default: if !letter.isMark { letters.append(letter) }
    }
  }
  return letters
}

extension Unicode.Scalar {
  fileprivate var isMark: Bool {
    if isASCII { return false }
    switch properties.generalCategory {
    case .nonspacingMark, .spacingMark, .enclosingMark: return true
    default: return false
    }
  }

  fileprivate var isWord: Bool {
    if isASCII { return ("a"..."z").contains(self) || ("0"..."9").contains(self) }
    switch properties.generalCategory {
    case .uppercaseLetter, .lowercaseLetter, .titlecaseLetter, .modifierLetter, .otherLetter,
      .decimalNumber, .letterNumber, .otherNumber:
      return true
    default: return false
    }
  }
}
