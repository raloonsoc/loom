import CryptoKit
import Foundation
import LoomCore
import Network
import Synchronization
import Testing
import UIKit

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
    /// The code it says no with at each endpoint.
    var refused: [String: Int] = [:]
    /// Nil when it does not keep the history of anyone.
    var history: [PlayRecord]?
    /// Nil when it does not let anyone change them.
    var covers: [String]?
    var requests: [String] = []
    var radio = Radio.onAir
    var cutsConverted = false
    var sendsParts = true
  }

  /// What a station does with who listens to it.
  enum Radio { case onAir, closing, silent }

  func radio(_ radio: Radio) { state.withLock { $0.radio = radio } }

  /// It hangs up halfway through the songs it converts, unless they start later.
  func cutConverted(_ isCut: Bool) { state.withLock { $0.cutsConverted = isCut } }

  /// Otherwise it sends the whole song whatever it is asked for.
  func sendParts(_ isAble: Bool) { state.withLock { $0.sendsParts = isAble } }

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
  func refuse(_ endpoint: String, _ isRefused: Bool = true, code: Int = 50) {
    state.withLock { $0.refused[endpoint] = isRefused ? code : nil }
  }

  /// The copy of what was heard. Nil when it does not keep any.
  var history: [PlayRecord]? {
    get { state.withLock(\.history) }
    set { state.withLock { $0.history = newValue } }
  }

  /// It lets anyone choose the covers of their playlists.
  func acceptCovers() { state.withLock { $0.covers = [] } }

  /// What has been asked for about covers, like "POST" with a picture.
  var covers: [String] { state.withLock(\.covers) ?? [] }

  private func cover(for request: String) -> Data? {
    state.withLock { state in
      guard let old = state.covers else { return nil }
      if request.contains("/hub/api/health") { return Self.ok(Data(#"{"ok":true}"#.utf8)) }
      guard request.contains("/playlists/p/cover") else { return nil }
      let method = request.prefix { $0 != " " }
      state.covers = old + [request.contains("JFIF") ? "\(method) JPEG" : String(method)]
      return Self.ok(Data())
    }
  }

  private struct Copy: Encodable {
    var ok = true
    var plays: [PlayRecord] = []
    var added = 0
    var next = 0
  }

  private func history(for request: String) -> Data? {
    guard request.contains(" /hub/api/history?") else { return nil }
    return state.withLock { state in
      guard let old = state.history else { return Self.missing }
      var page = Copy()
      if request.hasPrefix("POST") {
        let body = request.components(separatedBy: "\r\n\r\n").last ?? ""
        let new = (try? JSONDecoder().decode(PlayPage.self, from: Data(body.utf8)))?.plays ?? []
        state.history = old + new
        page.added = new.count
      } else {
        let after = request.firstMatch(of: /after=(\d+)/).flatMap { Int($0.1) } ?? 0
        page.plays = Array(old.dropFirst(after))
      }
      page.next = state.history?.count ?? 0
      return (try? JSONEncoder().encode(page)).map(Self.ok)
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

  private func answer(_ connection: NWConnection, after start: Data = Data()) {
    connection.receive(minimumIncompleteLength: 1, maximumLength: 16_384) { data, _, _, _ in
      guard let data else { return connection.cancel() }
      let all = start + data
      // Pictures are not text.
      let request = String(decoding: all, as: UTF8.self)
      // What is sent may come later than the request.
      let length = request.firstMatch(of: /(?i)content-length: (\d+)/).flatMap { Int($0.1) } ?? 0
      let sent = all.firstRange(of: Data("\r\n\r\n".utf8)).map { all.endIndex - $0.upperBound }
      if sent ?? 0 < length { return self.answer(connection, after: all) }
      let (isDown, answers, refused) = self.state.withLock {
        $0.requests.append(request)
        return ($0.isDown, $0.answers, $0.refused)
      }
      if isDown { return connection.cancel() }
      if self.state.withLock(\.cutsConverted), request.contains("maxBitRate="),
        !request.contains("timeOffset="), request.contains("id=first&")
      {
        return connection.send(
          content: Self.half, isComplete: true,
          completion: .contentProcessed { _ in connection.cancel() })
      }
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
      if let cover = self.cover(for: request) {
        connection.send(content: cover, completion: .contentProcessed { _ in })
        return self.answer(connection)
      }
      if let history = self.history(for: request) {
        connection.send(content: history, completion: .contentProcessed { _ in })
        return self.answer(connection)
      }
      if let code = asked.flatMap({ refused[$0.endpoint] }) {
        connection.send(
          content: Self.ok(Data(Self.no(code).utf8)), completion: .contentProcessed { _ in })
        return self.answer(connection)
      }
      let body = asked.flatMap { asked in answers[asked.endpoint]?(asked.values) }
      connection.send(
        content: body.map { Self.ok(Data(Self.success($0).utf8)) }
          ?? Self.response(to: request, inParts: self.state.withLock(\.sendsParts)),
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

  private static var half: Data {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: audio/ogg\r\nAccept-Ranges: none\r\n\r\n"
    let song = Bundle(for: SampleServer.self).url(forResource: "first", withExtension: "opus")
      .flatMap { try? Data(contentsOf: $0) }
    return Data(head.utf8) + (song.map { $0.prefix($0.count / 2) } ?? Data())
  }

  private static func response(to request: String, inParts: Bool) -> Data {
    if request.contains("/rest/getCoverArt?") {
      if request.contains("id=missing") { return missing }
      if request.contains("id=green") { return ok(plain(.systemGreen)) }
      return ok(request.contains("id=blue") ? plain(.systemBlue) : cover)
    }
    if request.contains("/rest/download?"), request.contains("id=refused") {
      return typed("application/json", Data(no(50).utf8))
    }
    if !request.contains("/rest/stream?"), !request.contains("/rest/download?") {
      return ping(request)
    }
    var name = request.firstMatch(of: /[?&]id=(\w+)/)?.1 ?? ""
    // What is left of the first one from its fifth second is as long as this.
    if name == "first", request.contains("timeOffset=") { name = "second" }
    let asked = request.firstMatch(of: /format=(\w+)/)?.1
    // One that only plays once it is converted.
    if name == "strange" {
      name = asked == nil ? "broken" : request.contains("timeOffset=") ? "second" : "first"
    }
    let format = asked ?? kinds[String(name)] ?? "flac"
    guard
      let file = Bundle(for: SampleServer.self).url(
        forResource: String(name), withExtension: String(format)),
      let song = try? Data(contentsOf: file)
    else { return missing }
    var status = "200 OK"
    var range = 0..<song.count
    var extra = ""
    if inParts, let asked = request.firstMatch(of: /(?i)range: bytes=(\d+)-(\d*)/),
      let from = Int(asked.1),
      from < song.count
    {
      range = from..<min((Int(asked.2) ?? song.count - 1) + 1, song.count)
      status = "206 Partial Content"
      extra = "Content-Range: bytes \(range.lowerBound)-\(range.upperBound - 1)/\(song.count)\r\n"
    }
    let head =
      "HTTP/1.1 \(status)\r\nContent-Type: audio/\(types[String(format)] ?? String(format))\r\nAccept-Ranges: bytes\r\n\(extra)Content-Length: \(range.count)\r\n\r\n"
    return Data(head.utf8) + (request.hasPrefix("HEAD") ? Data() : song[range])
  }

  /// Of the songs that are not in FLAC.
  private static let kinds: [String: Substring] = [
    "third": "opus", "dolby": "eac3", "atmos": "m4a",
  ]
  /// Some servers call Dolby even the files that hold it.
  private static let types = ["mp3": "mpeg", "m4a": "eac3"]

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

  private static let missing = Data("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".utf8)

  private static func no(_ code: Int) -> String {
    #"{"subsonic-response":{"status":"failed","error":{"code":\#(code),"message":"Not allowed"}}}"#
  }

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

  private static func plain(_ color: UIColor) -> Data {
    let size = CGSize(width: 8, height: 8)
    return UIGraphicsImageRenderer(size: size).pngData { context in
      color.setFill()
      context.fill(CGRect(origin: .zero, size: size))
    }
  }

  /// A red dot.
  private static let cover =
    Data(
      base64Encoded:
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8DwHwAFBQIAX8jx0gAAAABJRU5ErkJggg=="
    ) ?? Data()
}
