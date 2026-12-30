import CryptoKit
import Foundation
import Network
import Testing

/// Serves the songs of the test bundle like a Subsonic server does: over HTTP, by byte ranges and
/// without a file extension in the address. Whoever signs in needs the password "secret".
final class SampleServer: Sendable {
  private let listener: NWListener
  private let queue = DispatchQueue(label: "SampleServer")

  init() throws {
    listener = try NWListener(using: .tcp, on: .any)
  }

  func start() async throws -> URL {
    let queue = queue
    listener.newConnectionHandler = { connection in
      connection.start(queue: queue)
      Self.answer(connection)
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

  private static func answer(_ connection: NWConnection) {
    connection.receive(minimumIncompleteLength: 1, maximumLength: 16_384) { data, _, _, _ in
      guard let data, let request = String(data: data, encoding: .utf8) else {
        return connection.cancel()
      }
      connection.send(content: response(to: request), completion: .contentProcessed { _ in })
      answer(connection)
    }
  }

  private static func response(to request: String) -> Data {
    if request.contains("/rest/ping?") { return ping(request) }
    guard
      let (_, name, format) = request.firstMatch(of: /id=(\w+)&format=(\w+)/)?.output,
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
    return Data("HTTP/1.1 200 OK\r\nContent-Length: \(body.utf8.count)\r\n\r\n\(body)".utf8)
  }
}
