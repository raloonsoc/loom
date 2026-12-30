import Foundation

/// What some servers can do that is not part of Subsonic.
extension SubsonicClient {
  /// How the server says that two songs fit.
  public static let mixes = "mix"

  private static let unexpected = ServerError(
    code: 0, message: "The server sent an unexpected answer")

  // MARK: - Covers

  /// Whether the cover of a playlist can be replaced.
  public func canChangeCovers() async throws -> Bool {
    struct Health: Decodable { let ok: Bool }
    let body = try await unlessRefused {
      try await execute(URLRequest(url: address("hub/api/health")))
    }
    return body.flatMap { try? JSONDecoder().decode(Health.self, from: $0) }?.ok ?? false
  }

  /// Without an `image`, the playlist gets its usual cover back.
  public func setPlaylistCover(_ id: String, image: Data?) async throws {
    var request = URLRequest(url: address("hub/api/sonora/playlists/\(id.encoded)/cover"))
    request.httpMethod = image == nil ? "DELETE" : "POST"
    if let image {
      let boundary = UUID().uuidString
      request.setValue(
        "multipart/form-data; boundary=\(boundary)", forHTTPHeaderField: "Content-Type")
      let head = [
        "--\(boundary)", "Content-Disposition: form-data; name=\"file\"; filename=\"cover\"",
        "Content-Type: application/octet-stream", "", "",
      ].joined(separator: "\r\n")
      request.httpBody = Data(head.utf8) + image + Data("\r\n--\(boundary)--\r\n".utf8)
    }
    _ = try await execute(request, wait: Self.longWait)
  }

  // MARK: - History

  /// What the copy of the listening history has after `place`. Nil when the server does not keep one.
  public func savedPlays(after place: Int) async throws -> PlayPage? {
    try await plays(
      URLRequest(url: address("hub/api/history", login + [("after", String(place))])))
  }

  public func savePlays(_ plays: [PlayRecord]) async throws -> PlayPage? {
    var request = URLRequest(url: address("hub/api/history", login))
    request.httpMethod = "POST"
    request.setValue("application/json", forHTTPHeaderField: "Content-Type")
    request.httpBody = try JSONEncoder().encode(PlayPage(plays: plays))
    return try await self.plays(request)
  }

  private func plays(_ request: URLRequest) async throws -> PlayPage? {
    let body = try await unlessRefused { try await execute(request) }
    // Servers without it may show their web page.
    let page = body.flatMap { try? JSONDecoder().decode(PlayPage.self, from: $0) }
    return page.flatMap { $0.ok ? $0 : nil }
  }

  // MARK: - Joining songs like a DJ

  public func canMix() async throws -> Bool {
    do {
      let answer = try await execute(mixRequest("match"))
      // Others may show their web page instead of saying no.
      return (try? JSONDecoder().decode([String: String].self, from: answer)) != nil
    } catch let error as ServerError {
      // It complains about the missing songs only if it knows what this is.
      return error.code == -400
    }
  }

  /// What the server thinks of playing each of `next` after `song`: `mixes` when they fit.
  public func mixes(after song: String, next: [String]) async throws -> [String: String] {
    try decoded(await execute(mixRequest("match", song, next)))
  }

  /// How to join two songs. Nil while the server is still preparing it; it says no with an error.
  public func mix(_ song: String, into next: String) async throws -> Join? {
    struct Progress: Decodable { let state: String? }
    let answer = try await execute(mixRequest("join", song, [next]), wait: Self.longWait)
    let progress: Progress = try decoded(answer)
    return progress.state == "ready" ? try decoded(answer) : nil
  }

  public func mixAudio(_ song: String, into next: String, to file: URL) async throws {
    let request = mixRequest("audio", song, [next])
    let downloaded = try await checked {
      try await session.download(for: request)
    } again: {
      true
    }
    defer { try? FileManager.default.removeItem(at: downloaded) }
    try? FileManager.default.removeItem(at: file)
    try FileManager.default.moveItem(at: downloaded, to: file)
  }

  private func decoded<Answer: Decodable>(_ body: Data) throws -> Answer {
    do { return try JSONDecoder().decode(Answer.self, from: body) } catch is DecodingError {
      throw Self.unexpected
    }
  }

  private func mixRequest(
    _ what: String, _ song: String? = nil, _ next: [String] = []
  ) -> URLRequest {
    let songs = (song.map { [("a", $0)] } ?? []) + next.map { ("b", $0) }
    return URLRequest(url: address("hub/api/automix/\(what)", login + songs))
  }
}
