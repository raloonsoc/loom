import Foundation
import Network

enum LocalNetwork {
  private static let patience: TimeInterval = 1

  /// Whether iOS is what keeps the app from reaching `url`. A request that fails for it looks the same as a server
  /// that is down.
  static func isDenied(for url: URL) async -> Bool {
    let usual: NWEndpoint.Port = url.scheme == "https" ? .https : .http
    let port = url.port.flatMap { UInt16(exactly: $0) }.flatMap(NWEndpoint.Port.init) ?? usual
    guard let host = url.host(percentEncoded: false) else { return false }
    let connection = NWConnection(host: NWEndpoint.Host(host), port: port, using: .tcp)
    let queue = DispatchQueue(label: "LocalNetwork")
    let answers = AsyncStream<Bool> { answers in
      connection.stateUpdateHandler = { @Sendable [weak connection] state in
        switch state {
        case .waiting:
          answers.yield(connection?.currentPath?.unsatisfiedReason == .localNetworkDenied)
        case .ready, .failed, .cancelled: answers.yield(false)
        default: break
        }
      }
      queue.asyncAfter(deadline: .now() + patience) { @Sendable in answers.yield(false) }
    }
    connection.start(queue: queue)
    defer { connection.cancel() }
    for await answer in answers { return answer }
    return false
  }
}
