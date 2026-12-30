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

  private typealias Answer = @Sendable ([String: String]) -> String

  private struct State {
    var isDown = false
    var answers: [String: Answer] = [:]
    var refused: Set<String> = []
    var requests: [String] = []
    var radio = Radio.onAir
  }

  /// What a station does with who listens to it.
  enum Radio { case onAir, closing, silent }

  func radio(_ radio: Radio) { state.withLock { $0.radio = radio } }

  /// How many times someone has tuned in to the station.
  var listeners: Int {
    state.withLock(\.requests).count { $0.hasPrefix("GET /live/jazz ") }
  }

  /// It hangs up without an answer.
  func goDown(_ isDown: Bool) { state.withLock { $0.isDown = isDown } }

  /// What it says at an endpoint, depending on what it is asked with.
  func answer(_ endpoint: String, _ body: @escaping @Sendable ([String: String]) -> String) {
    state.withLock { $0.answers[endpoint] = body }
  }

  /// It says no at an endpoint, like when a playlist is of someone else.
  func refuse(_ endpoint: String, _ isRefused: Bool = true) {
    state.withLock { state in
      if isRefused { state.refused.insert(endpoint) } else { state.refused.remove(endpoint) }
    }
  }

  /// What each request so far was asked with.
  func requests(to endpoint: String) -> [[String: String]] {
    state.withLock(\.requests).compactMap(Self.asked).filter { $0.endpoint == endpoint }
      .map(\.values)
  }

  private static func asked(_ request: String) -> (endpoint: String, values: [String: String])? {
    guard let address = request.split(separator: " ").dropFirst().first,
      let parts = URLComponents(string: String(address)), parts.path.hasPrefix("/rest/")
    else { return nil }
    var form = URLComponents()
    form.percentEncodedQuery =
      parts.percentEncodedQuery ?? request.components(separatedBy: "\r\n\r\n").last
    let values = Dictionary(
      (form.queryItems ?? []).map { ($0.name, $0.value ?? "") },
      // Several songs come as "1,2,3".
      uniquingKeysWith: { "\($0),\($1)" })
    return (String(parts.path.dropFirst("/rest/".count)), values)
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
      let (isDown, answers, refused) = self.state.withLock {
        $0.requests.append(request)
        return ($0.isDown, $0.answers, $0.refused)
      }
      if isDown { return connection.cancel() }
      if request.contains(" /live/jazz ") { return self.broadcast(to: connection) }
      if let kind = request.firstMatch(of: /\/live\/jazz\.(pls|m3u)/)?.1 {
        let host = request.firstMatch(of: /(?i)host: (\S+)/)?.1 ?? ""
        let stream = "http://\(host)/live/jazz\n"
        let list =
          kind == "pls"
          ? Self.typed("audio/x-scpls", Data("[playlist]\nFile1=\(stream)".utf8))
          : Self.typed("audio/x-mpegurl", Data("#EXTM3U\n#EXTINF:-1,Jazz\n\(stream)".utf8))
        connection.send(content: list, completion: .contentProcessed { _ in })
        return self.answer(connection)
      }
      let asked = Self.asked(request)
      if let asked, refused.contains(asked.endpoint) {
        connection.send(
          content: Self.ok(Data(Self.no.utf8)), completion: .contentProcessed { _ in })
        return self.answer(connection)
      }
      let body = asked.flatMap { asked in answers[asked.endpoint]?(asked.values) }
      connection.send(
        content: body.map { Self.ok(Data(Self.success($0).utf8)) } ?? Self.response(to: request),
        completion: .contentProcessed { _ in })
      self.answer(connection)
    }
  }

  /// Like the usual servers of stations: some seconds at once, and then as they are heard, without
  /// saying how long it is. A request for a part gets everything.
  private func broadcast(to connection: NWConnection) {
    let head = "HTTP/1.0 200 OK\r\nContent-Type: audio/mpeg\r\nicy-name: Jazz\r\n\r\n"
    connection.send(content: Data(head.utf8), completion: .contentProcessed { _ in })
    guard
      let file = Bundle(for: SampleServer.self).url(forResource: "first", withExtension: "mp3"),
      let song = try? Data(contentsOf: file)
    else { return connection.cancel() }
    send(song, from: 0, count: song.count / 2, to: connection)
  }

  private func send(_ song: Data, from start: Int, count: Int, to connection: NWConnection) {
    let radio = state.withLock(\.radio)
    if radio == .closing { return connection.cancel() }
    let end = min(start + count, song.count)
    if radio == .onAir {
      connection.send(
        content: song[start..<end],
        completion: .contentProcessed { error in if error != nil { connection.cancel() } })
    }
    if case .cancelled = connection.state { return }
    queue.asyncAfter(deadline: .now() + 0.25) { [weak self] in
      // A second lasts about 12 KB.
      self?.send(song, from: end == song.count ? 0 : end, count: 3_200, to: connection)
    }
  }

  private static func response(to request: String) -> Data {
    if request.contains("/rest/getCoverArt?") { return ok(cover) }
    if request.contains("/rest/download?"), request.contains("id=refused") {
      return typed("application/json", Data(no.utf8))
    }
    if !request.contains("/rest/stream?"), !request.contains("/rest/download?") {
      return ping(request)
    }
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
      ? success(#""version":"1.16.1""#)
      : #"{"subsonic-response":{"status":"failed","error":{"code":40,"message":"No"}}}"#
    return ok(Data(body.utf8))
  }

  private static let no =
    #"{"subsonic-response":{"status":"failed","error":{"code":50,"message":"Not allowed"}}}"#

  private static func success(_ body: String) -> String {
    #"{"subsonic-response":{"status":"ok",\#(body)}}"#
  }

  private static func typed(_ type: String, _ body: Data) -> Data {
    Data("HTTP/1.1 200 OK\r\nContent-Type: \(type)\r\nContent-Length: \(body.count)\r\n\r\n".utf8)
      + body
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
