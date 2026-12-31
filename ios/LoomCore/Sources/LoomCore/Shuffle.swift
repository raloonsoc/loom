public enum Shuffle {
  public static func pure(_ songs: [Song], using random: inout some RandomNumberGenerator) -> [Int]
  {
    songs.indices.shuffled(using: &random)
  }

  /// At most so many of them, any of them.
  public static func some(
    of songs: [Song], most: Int, using random: inout some RandomNumberGenerator
  ) -> [Song] {
    Array(songs.shuffled(using: &random).prefix(most))
  }

  public static let week = 7 * 24 * 3600 * 1000

  /// Random, but spreads each artist evenly over the list and pushes back what was heard lately. `heard` says
  /// when each song last played, by its id; anything within `memory` counts as recent. Times are in
  /// milliseconds.
  public static func balanced(
    _ songs: [Song], heard: [String: Int], now: Int, memory: Int = week,
    using random: inout some RandomNumberGenerator
  ) -> [Int] {
    let recency = songs.map { song in
      heard[song.id].map { min(max(1 - Double(now - $0) / Double(memory), 0), 1) } ?? 0
    }
    let artists = songs.map { $0.artist?.lowercased() }
    var place = [Double](repeating: 0, count: songs.count)
    for (_, group) in songs.indices.grouped(by: { artists[$0] ?? "\0\($0)" }) {
      let offset = Double.random(in: 0..<1, using: &random)
      let order = group.map { ($0, recency[$0] + Double.random(in: 0..<0.5, using: &random)) }
        .sorted { $0.1 < $1.1 }
      for (n, (i, _)) in order.enumerated() {
        let jitter = Double.random(in: -0.15..<0.15, using: &random)
        place[i] = (Double(n) + offset + jitter) / Double(group.count) + recency[i] * 0.6
      }
    }
    var order = songs.indices.sorted { place[$0] < place[$1] }
    func together(_ a: Int, _ b: Int) -> Bool { artists[a] != nil && artists[a] == artists[b] }
    for i in order.indices.dropFirst() where together(order[i], order[i - 1]) {
      let near = (i + 1)..<max(i + 1, min(order.count, i + 40))
      if let swap = near.first(where: { !together(order[$0], order[i - 1]) }) {
        order.insert(order.remove(at: swap), at: i)
      }
    }
    return order
  }
}

/// Gives the same numbers every time for the same seed, which the one of the system does not.
public struct SeededGenerator: RandomNumberGenerator, Sendable {
  private var state: UInt64

  public init(seed: Int) { state = UInt64(bitPattern: Int64(seed)) }

  /// SplitMix64.
  public mutating func next() -> UInt64 {
    state &+= 0x9E37_79B9_7F4A_7C15
    var mixed = state
    mixed = (mixed ^ (mixed >> 30)) &* 0xBF58_476D_1CE4_E5B9
    mixed = (mixed ^ (mixed >> 27)) &* 0x94D0_49BB_1331_11EB
    return mixed ^ (mixed >> 31)
  }
}
