import CryptoKit
import Foundation
import Network
import Synchronization
import Testing

/// Serves the songs of the test bundle like a Subsonic server does: over HTTP, by byte ranges and
/// without a file extension in the address. Whoever signs in needs the password "secret".
final class SampleServer: Sendable {
  private let listener: NWListener
  private let queue = DispatchQueue(label: "SampleServer")
  private let state = Mutex(State())

  private struct State {
    var isDown = false
    var requests: [String] = []
  }

  /// It hangs up without an answer.
  func goDown(_ isDown: Bool) { state.withLock { $0.isDown = isDown } }

  /// What each request so far was asked with.
  func requests(to endpoint: String) -> [[String: String]] {
    state.withLock(\.requests).compactMap { request in
      guard let address = request.split(separator: " ").dropFirst().first,
        let parts = URLComponents(string: String(address)), parts.path == "/rest/\(endpoint)"
      else { return nil }
      var form = URLComponents()
      form.percentEncodedQuery =
        parts.percentEncodedQuery ?? request.components(separatedBy: "\r\n\r\n").last
      return Dictionary(
        (form.queryItems ?? []).map { ($0.name, $0.value ?? "") }, uniquingKeysWith: { $1 })
    }
  }

  init() throws {
    listener = try NWListener(using: .tcp, on: .any)
  }

  func start() async throws -> URL {
    let queue = queue
    listener.newConnectionHandler = { [weak self] connection in
      connection.start(queue: queue)
      self?.answer(connection)
    }
    let states = AsyncStream<NWListener.State> { states in
      listener.stateUpdateHandler = { states.yield($0) }
    }
    listener.start(queue: queue)
    for await state in states {
      switch state {
      case .ready:
        let port = try #require(listener.port)
        return try #require(URL(string: "http://127.0.0.1:\(port)/rest/stream"))
      case .failed(let error): throw error
      default: continue
      }
    }
    throw CancellationError()
  }

  func stop() { listener.cancel() }

  private func answer(_ connection: NWConnection) {
    connection.receive(minimumIncompleteLength: 1, maximumLength: 16_384) { data, _, _, _ in
      guard let data, let request = String(data: data, encoding: .utf8) else {
        return connection.cancel()
      }
      let isDown = self.state.withLock {
        $0.requests.append(request)
        return $0.isDown
      }
      if isDown { return connection.cancel() }
      connection.send(content: Self.response(to: request), completion: .contentProcessed { _ in })
      self.answer(connection)
    }
  }

  private static func response(to request: String) -> Data {
    if request.contains("/rest/getCoverArt?") { return ok(cover) }
    if !request.contains("/rest/stream?") { return ping(request) }
    let name = request.firstMatch(of: /[?&]id=(\w+)/)?.1 ?? ""
    let format = request.firstMatch(of: /format=(\w+)/)?.1 ?? (name == "third" ? "opus" : "flac")
    guard
      let file = Bundle(for: SampleServer.self).url(
        forResource: String(name), withExtension: String(format)),
      let song = try? Data(contentsOf: file)
    else { return Data("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".utf8) }
    var status = "200 OK"
    var range = 0..<song.count
    var extra = ""
    if let asked = request.firstMatch(of: /(?i)range: bytes=(\d+)-(\d*)/), let from = Int(asked.1),
      from < song.count
    {
      range = from..<min((Int(asked.2) ?? song.count - 1) + 1, song.count)
      status = "206 Partial Content"
      extra = "Content-Range: bytes \(range.lowerBound)-\(range.upperBound - 1)/\(song.count)\r\n"
    }
    let head =
      "HTTP/1.1 \(status)\r\nContent-Type: audio/\(format == "mp3" ? "mpeg" : format)\r\nAccept-Ranges: bytes\r\n\(extra)Content-Length: \(range.count)\r\n\r\n"
    return Data(head.utf8) + (request.hasPrefix("HEAD") ? Data() : song[range])
  }

  private static func ping(_ request: String) -> Data {
    let login = request.firstMatch(of: /t=(?<token>\w+)&s=(?<salt>\w+)/)
    let token = Insecure.MD5.hash(data: Data("secret\(login?.salt ?? "")".utf8))
      .map { String(format: "%02x", $0) }.joined()
    let body =
      login.map { $0.token == token } == true
      ? #"{"subsonic-response":{"status":"ok"}}"#
      : #"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"No"}}}"#
    return ok(Data(body.utf8))
  }

  private static func ok(_ body: Data) -> Data {
    Data("HTTP/1.1 200 OK\r\nContent-Length: \(body.count)\r\n\r\n".utf8) + body
  }

  /// A red dot.
  private static let cover =
    Data(
      base64Encoded:
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg=="
    ) ?? Data()
}
