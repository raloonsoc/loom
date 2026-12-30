import Foundation
import Synchronization
import Testing

@testable import LoomCore

/// Answers what it was told to, in order, to whoever asks for its address.
final class MockServer: Sendable {
  struct Request: Sendable {
    let method: String
    let url: URL
    let body: String

    var path: String { url.path(percentEncoded: true) }

    func values(_ name: String) -> [String] {
      let parts = URLComponents(url: url, resolvingAgainstBaseURL: false)
      return parts?.queryItems?.filter { $0.name == name }.compactMap(\.value) ?? []
    }

    func value(_ name: String) -> String? { values(name).first }
  }

  enum Answer: Sendable {
    case body(String, status: Int, after: TimeInterval)
    case failure(URLError.Code)
  }

  private struct State {
    var answers: [Answer] = []
    var requests: [Request] = []
    var read = 0
  }

  private static let servers = Mutex<[String: MockServer]>([:])
  private let host = "\(UUID().uuidString.lowercased()).example"
  private let state = Mutex(State())

  init() { Self.servers.withLock { $0[host] = self } }

  func client() throws -> SubsonicClient {
    let configuration = URLSessionConfiguration.ephemeral
    configuration.protocolClasses = [Connection.self]
    let address = try #require(ServerAddress("https://\(host)/music"))
    return SubsonicClient(
      server: address, user: "me", password: "secret", configuration: configuration)
  }

  func answer(_ body: String, status: Int = 200, after: TimeInterval = 0) {
    state.withLock { $0.answers.append(.body(body, status: status, after: after)) }
  }

  func fail(_ code: URLError.Code) { state.withLock { $0.answers.append(.failure(code)) } }

  func ok(_ body: String) { answer(#"{"subsonic-response":{"status":"ok",\#(body)}}"#) }

  func refuse() {
    answer(
      #"{"subsonic-response":{"status":"failed","error":{"code":0,"message":"not implemented"}}}"#)
  }

  var requestCount: Int { state.withLock { $0.requests.count } }

  /// The oldest one that has not been taken yet.
  func takeRequest() throws -> Request {
    try #require(
      state.withLock { state in
        guard state.read < state.requests.count else { return nil }
        state.read += 1
        return state.requests[state.read - 1]
      })
  }

  private func respond(to request: Request) -> Answer {
    state.withLock { state in
      state.requests.append(request)
      return state.answers.isEmpty ? .failure(.badServerResponse) : state.answers.removeFirst()
    }
  }

  private final class Connection: URLProtocol, @unchecked Sendable {
    private let stopped = Mutex(false)

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() { stopped.withLock { $0 = true } }

    override func startLoading() {
      guard let url = request.url, let host = url.host(),
        let server = MockServer.servers.withLock({ $0[host] })
      else { return fail(.cannotFindHost) }
      let asked = Request(method: request.httpMethod ?? "", url: url, body: sent)
      switch server.respond(to: asked) {
      case .failure(let code): fail(code)
      case .body(let body, let status, let wait):
        DispatchQueue.global().asyncAfter(deadline: .now() + wait) { [self] in
          if !stopped.withLock({ $0 }) { succeed(body, status, url) }
        }
      }
    }

    private func succeed(_ body: String, _ status: Int, _ url: URL) {
      guard
        let response = HTTPURLResponse(
          url: url, statusCode: status, httpVersion: nil, headerFields: nil)
      else { return }
      client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
      client?.urlProtocol(self, didLoad: Data(body.utf8))
      client?.urlProtocolDidFinishLoading(self)
    }

    private func fail(_ code: URLError.Code) {
      client?.urlProtocol(self, didFailWithError: URLError(code))
    }

    private var sent: String {
      guard let stream = request.httpBodyStream else { return "" }
      stream.open()
      defer { stream.close() }
      var data = Data()
      var some = [UInt8](repeating: 0, count: 4096)
      while case let count = stream.read(&some, maxLength: some.count), count > 0 {
        data += some[..<count]
      }
      return String(decoding: data, as: UTF8.self)
    }
  }
}
