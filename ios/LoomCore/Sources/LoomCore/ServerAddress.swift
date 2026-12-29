import Foundation

public struct ServerAddress: Hashable, Sendable {
  public let url: URL

  /// Accepts what people type: no scheme, a trailing slash, or the /rest path.
  public init?(_ typed: String) {
    var text = typed.trimmingCharacters(in: .whitespacesAndNewlines).withoutTrailingSlashes
    if text.hasSuffix("/rest") {
      text = String(text.dropLast("/rest".count)).withoutTrailingSlashes
    }
    // Only a scheme so far, which would pass for a server called "http".
    if text.hasSuffix(":") { return nil }
    if !text.contains("://") { text = "http://" + text }
    guard
      var parts = URLComponents(string: text + "/", encodingInvalidCharacters: false),
      let scheme = parts.scheme?.lowercased(), ["http", "https"].contains(scheme),
      let host = parts.host, !host.isEmpty
    else { return nil }
    parts.scheme = scheme
    guard let url = parts.url else { return nil }
    self.url = url
  }
}

extension String {
  fileprivate var withoutTrailingSlashes: String {
    var text = self[...]
    while text.hasSuffix("/") { text.removeLast() }
    return String(text)
  }
}
