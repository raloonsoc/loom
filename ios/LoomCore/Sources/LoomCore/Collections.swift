extension Sequence {
  /// Like `Dictionary(grouping:)`, but always in the same order: the one in which each key comes first.
  func grouped<Key: Hashable>(by key: (Element) -> Key) -> [(key: Key, items: [Element])] {
    var places: [Key: Int] = [:]
    var groups: [(key: Key, items: [Element])] = []
    for item in self {
      let key = key(item)
      if let place = places[key] {
        groups[place].items.append(item)
      } else {
        places[key] = groups.count
        groups.append((key, [item]))
      }
    }
    return groups
  }

  func unique<Key: Hashable>(by key: (Element) -> Key) -> [Element] {
    var seen: Set<Key> = []
    return filter { seen.insert(key($0)).inserted }
  }

  func counted<Key: Hashable>(by key: (Element) -> Key) -> [Key: Int] {
    reduce(into: [:]) { $0[key($1), default: 0] += 1 }
  }
}
