import Foundation
import LoomCore

/// What is found while someone types: at once what the phone knows, and then what the server adds.
@Observable
final class Search {
  private(set) var found = Found()
  private(set) var error: (any Error)?
  /// The server has not answered yet.
  private(set) var isBusy = false

  @ObservationIgnored private let library: Library

  init(_ library: Library) { self.library = library }

  /// Cancel it when there are other words to look for.
  func look(for words: String) async {
    let words = words.trimmingCharacters(in: .whitespacesAndNewlines)
    error = nil
    isBusy = words.count >= Self.fewestLetters
    let here = words.isEmpty ? Found() : await library.find(words)
    if Task.isCancelled { return }
    found = here
    if !isBusy { return }
    do {
      try await Task.sleep(for: Self.pause)
      let more = try await library.search(words)
      if Task.isCancelled { return }
      found = library.adding(more, to: here)
    } catch {
      if Task.isCancelled { return }
      self.error = error
    }
    isBusy = false
  }

  private static let fewestLetters = 2
  /// How long to wait for another letter.
  private static let pause = Duration.milliseconds(350)
}
