import Network

/// How the phone is connected.
struct Connection {
  /// With mobile data.
  var isExpensive = false
  /// Little data should be used.
  var isConstrained = false

  static func current() async -> Connection {
    for await path in NWPathMonitor() {
      return Connection(isExpensive: path.isExpensive, isConstrained: path.isConstrained)
    }
    return Connection()
  }
}
