public enum Repeat: String, Codable, Sendable { case off, all, one }

public struct QueueItem: Hashable, Codable, Identifiable, Sendable {
  public let id: Int
  public let song: Song
  /// Added by hand.
  public internal(set) var isManual = false
}

/// Says in which order to play some songs, by their places.
public typealias Order = ([Song]) -> [Int]

/// What plays and in which order. Nothing changes it, so undoing is going back to an earlier value.
///
/// Songs added by hand always sit together right after the current one, before the rest of the list being
/// played. `unshuffled` keeps the original order of that list while shuffle is on.
public struct PlayQueue: Hashable, Codable, Sendable {
  public private(set) var items: [QueueItem] = []
  public private(set) var cursor = 0
  public private(set) var source: String?
  public var repeats = Repeat.off
  public private(set) var unshuffled: [QueueItem]?
  /// The user moved songs around, so their order means something even while shuffled.
  public private(set) var isArranged = false
  private var anchor: Int?
  private var nextId = 0

  public init(
    _ songs: [Song] = [], start: Int = 0, source: String? = nil, repeats: Repeat = .off
  ) {
    items = songs.enumerated().map { QueueItem(id: $0.offset, song: $0.element) }
    cursor = min(max(start, 0), max(songs.count - 1, 0))
    self.source = source
    self.repeats = repeats
    nextId = songs.count
  }

  /// Starts `songs` already shuffled, with no particular song first.
  public init(shuffling songs: [Song], source: String?, repeats: Repeat, order: Order) {
    self.init(songs, source: source, repeats: repeats)
    unshuffled = items
    items = order(songs).map { items[$0] }
  }

  public var current: QueueItem? { items.indices.contains(cursor) ? items[cursor] : nil }
  public var isShuffled: Bool { unshuffled != nil }
  public var isEmpty: Bool { items.isEmpty }
  public var upcoming: [QueueItem] { Array(items.dropFirst(cursor + 1)) }
  public var pendingManual: Int { items.dropFirst(cursor + 1).prefix { $0.isManual }.count }

  public func playNext(_ songs: [Song]) -> PlayQueue { inserting(songs, after: 0) }

  public func addToQueue(_ songs: [Song]) -> PlayQueue { inserting(songs, after: pendingManual) }

  private func inserting(_ songs: [Song], after offset: Int) -> PlayQueue {
    if songs.isEmpty { return self }
    if isEmpty { return PlayQueue(songs, repeats: repeats) }
    var queue = self
    let added = songs.enumerated().map {
      QueueItem(id: nextId + $0.offset, song: $0.element, isManual: true)
    }
    queue.items.insert(contentsOf: added, at: cursor + 1 + offset)
    queue.nextId += songs.count
    return queue
  }

  /// The song after the current one when it ends by itself, or nil when the music stops.
  public func afterEnd(_ reshuffle: Order) -> PlayQueue? {
    repeats == .one ? self : next(reshuffle)
  }

  public func next(_ reshuffle: Order) -> PlayQueue? {
    if cursor + 1 < items.count { return at(cursor + 1) }
    return repeats == .off || isEmpty ? nil : restarted(reshuffle)
  }

  private func at(_ cursor: Int) -> PlayQueue {
    var queue = self
    queue.cursor = cursor
    return queue
  }

  private func restarted(_ reshuffle: Order) -> PlayQueue {
    var queue = at(0)
    let list = (unshuffled ?? items).filter { !$0.isManual }
    if list.isEmpty { return queue }
    queue.items = list
    guard isShuffled else { return queue }
    var order = reshuffle(list.map(\.song)).map { list[$0] }
    // Never the same song twice in a row across the restart.
    if order.count > 1, order[0].id == current?.id { order.append(order.removeFirst()) }
    queue.items = order
    queue.anchor = nil
    queue.isArranged = false
    return queue
  }

  /// On the last song of a list that repeats, puts the next round after it, so that what follows can be seen
  /// and changed before it plays. The song before goes at the very end, where going back looks for it.
  public func goRound(_ reshuffle: Order) -> PlayQueue {
    guard repeats == .all, let current, cursor == items.count - 1 else { return self }
    let list = (unshuffled ?? items).filter { !$0.isManual && $0.id != current.id }
    if list.isEmpty { return self }
    var queue = at(0)
    queue.items = [current] + list
    guard isShuffled else { return queue }
    let before = cursor > 0 ? items[cursor - 1].id : nil
    let order = reshuffle(list.map(\.song)).map { list[$0] }
    queue.items = [current]
    queue.items += order.filter { $0.id != before }
    queue.items += order.filter { $0.id == before }
    queue.anchor = lastListed?.id ?? anchor
    queue.isArranged = false
    return queue
  }

  public func previous() -> PlayQueue? {
    if cursor == 0 { return repeats == .all && items.count > 1 ? at(items.count - 1) : nil }
    var queue = at(cursor - 1)
    let after = items[cursor...]
    queue.items.removeSubrange(cursor...)
    queue.items += after.filter(\.isManual)
    queue.items += after.filter { !$0.isManual }
    return queue
  }

  /// Jumping over songs added by hand leaves them waiting right after the chosen one.
  public func jump(to id: Int) -> PlayQueue {
    guard let target = place(of: id) else { return self }
    if target <= cursor || items[target].isManual { return at(target) }
    let list = cursor + 1 + pendingManual
    var queue = self
    let skipped = items[(cursor + 1)..<list]
    queue.items.insert(contentsOf: skipped, at: target + 1)
    queue.items.removeSubrange((cursor + 1)..<list)
    queue.cursor = target - skipped.count
    return queue
  }

  public func remove(_ id: Int) -> PlayQueue {
    guard let place = place(of: id), place != cursor else { return self }
    var queue = at(place < cursor ? cursor - 1 : cursor)
    queue.items.remove(at: place)
    queue.unshuffled?.removeAll { $0.id == id }
    return queue
  }

  public func clearManual() -> PlayQueue {
    var queue = self
    queue.items.removeSubrange((cursor + 1)..<(cursor + 1 + pendingManual))
    return queue
  }

  /// Moves an upcoming song to where `target` is. It joins the group it lands in.
  public func move(_ id: Int, to target: Int) -> PlayQueue {
    guard let from = place(of: id), let to = place(of: target), from > cursor, to > cursor,
      from != to
    else { return self }
    var queue = self
    var item = queue.items.remove(at: from)
    let wasManual = item.isManual
    let manualAfter = to < queue.items.count && queue.items[to].isManual
    let manualBefore = to - 1 == cursor || queue.items[to - 1].isManual
    item.isManual = manualAfter || (wasManual && manualBefore)
    queue.items.insert(item, at: to)
    if item.isManual, !wasManual {
      queue.unshuffled?.removeAll { $0.id == id }
    } else if wasManual, !item.isManual {
      queue.unshuffled?.append(item)
    }
    queue.isArranged = true
    return queue
  }

  /// Upcoming songs whose order nobody chose.
  public var loose: [QueueItem] {
    !isShuffled || isArranged || pendingManual > 0 ? [] : upcoming
  }

  /// Plays one of the `loose` songs sooner.
  public func bringNext(_ id: Int) -> PlayQueue {
    guard loose.contains(where: { $0.id == id }), let place = place(of: id) else { return self }
    var queue = self
    queue.items.insert(queue.items.remove(at: place), at: cursor + 1)
    return queue
  }

  public func shuffle(_ order: Order) -> PlayQueue {
    guard !isShuffled, let current else { return self }
    let list = items.filter { !$0.isManual }
    let rest = list.filter { $0.id != current.id }
    var queue = at(0)
    queue.items =
      [current] + upcoming.prefix(pendingManual) + order(rest.map(\.song)).map { rest[$0] }
    queue.unshuffled = list
    queue.anchor = lastListed?.id
    queue.isArranged = false
    return queue
  }

  public func unshuffle() -> PlayQueue {
    guard let list = unshuffled else { return self }
    var queue = self
    queue.unshuffled = nil
    guard let current else { return queue }
    let from = lastListed?.id ?? anchor
    let place = list.firstIndex { $0.id == from }.map { $0 + 1 } ?? 0
    let before = list[..<place] + (current.isManual ? [current] : [])
    queue.items = Array(before)
    queue.items += upcoming.prefix(pendingManual)
    queue.items += list[place...]
    queue.cursor = max(before.count - 1, 0)
    queue.anchor = nil
    queue.isArranged = false
    return queue
  }

  private var lastListed: QueueItem? { items.prefix(cursor + 1).last { !$0.isManual } }

  private func place(of id: Int) -> Int? { items.firstIndex { $0.id == id } }
}
