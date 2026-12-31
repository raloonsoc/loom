import LoomCore
import SwiftUI

struct AlbumsScreen: View {
  let source: AlbumSource
  /// Another order, once it is chosen.
  @State private var order: AlbumList?

  var body: some View {
    AlbumFeedGrid(source: order.map(AlbumSource.sorted) ?? source, order: sorting)
      .background(Color.page)
      .navigationTitle(title)
      .navigationBarTitleDisplayMode(.inline)
  }

  private var sorting: Binding<AlbumList>? {
    guard case .sorted(let list) = source else { return nil }
    return Binding(get: { order ?? list }, set: { order = $0 })
  }

  private var title: String {
    switch source {
    case .sorted: "Albums"
    case .genre(let name): name
    case .decade(let first): "\(String(first))s"
    }
  }
}

struct AlbumFeedGrid: View {
  let source: AlbumSource
  /// Nil if it cannot be changed.
  let order: Binding<AlbumList>?
  @Environment(Library.self) private var library

  var body: some View {
    // Each list starts from its beginning.
    FeedGrid(feed: library.feed(source), total: total, order: order).id(source)
  }

  /// The server never says how many there are. The most played are only those that have been played.
  private var total: Int? {
    if let total = library.feed(source).total { return total }
    guard case .sorted(let list) = source, list != .mostPlayed else { return nil }
    return library.index?.albums.count
  }
}

private struct FeedGrid: View {
  let feed: AlbumFeed
  let total: Int?
  let order: Binding<AlbumList>?
  @State private var isNearEnd = false

  private struct Place: Equatable {
    let isNearEnd: Bool
    let pages: Int
  }

  var body: some View {
    ScrollView {
      head
      AlbumGrid(albums: feed.albums)
      if let gap { GapView(gap: gap) }
    }
    .onScrollGeometryChange(for: Bool.self) { space in
      let left = space.contentSize.height - space.visibleRect.maxY
      return left < space.containerSize.height * Self.screensAhead
    } action: {
      isNearEnd = $1
    }
    .task { await feed.open() }
    .task(id: Place(isNearEnd: isNearEnd, pages: feed.pages)) {
      guard isNearEnd, feed.pages > 0, feed.hasMore else { return }
      // The page that has just come may still be missing from the size of the list.
      try? await Task.sleep(for: .milliseconds(50))
      if !Task.isCancelled { await feed.more() }
    }
  }

  private var head: some View {
    HStack {
      if let total { Text(count(total, "album")).foregroundStyle(Color.muted) }
      Spacer()
      if let order {
        Menu {
          Picker("Sort albums", selection: order) {
            ForEach(Self.orders, id: \.self) { Text($0.name).tag($0) }
          }
        } label: {
          Label(order.wrappedValue.name, icon: .arrowUpDown, 18).labelStyle(.titleAndIcon)
            .frame(minHeight: 44)
            .contentShape(.rect)
        }
        .tint(.primary)
        .accessibilityLabel("Sort albums")
        .accessibilityValue(Text(order.wrappedValue.name))
      }
    }
    .font(.loom(.subheadline, .medium))
    .frame(minHeight: 44)
    .padding(.horizontal, 20)
  }

  private var gap: Gap? {
    if feed.isLoading { return .loading }
    if let error = feed.error {
      // What was kept is shown, but nothing has been read yet.
      return .failed(error.friendly) {
        Task { feed.pages == 0 ? await feed.open() : await feed.more() }
      }
    }
    if feed.hasMore { return .loading }
    return feed.albums.isEmpty ? .empty("No albums here.") : nil
  }

  private static let screensAhead: CGFloat = 2
  private static let orders = [AlbumList.name, .artist, .added, .mostPlayed]
}

extension AlbumList {
  fileprivate var name: LocalizedStringKey {
    switch self {
    case .artist: "Artist"
    case .added: "Newest"
    case .mostPlayed: "Most played"
    default: "A–Z"
    }
  }
}

struct AlbumGrid: View {
  let albums: [Album]
  /// Says when they are from instead of by whom.
  var isOfArtist = false
  @Environment(Playback.self) private var playback
  @Environment(\.dynamicTypeSize) private var type

  var body: some View {
    let playing = playback.current?.albumId
    // Very large text needs the whole width.
    let width: CGFloat = type.isAccessibilitySize ? 280 : 150
    LazyVGrid(
      columns: [GridItem(.adaptive(minimum: width), spacing: 16, alignment: .top)], spacing: 18
    ) {
      ForEach(albums) { album in
        AlbumTile(
          album: album, note: isOfArtist ? album.whenAndHowLong : nil, width: nil,
          isPlaying: playing.map(album.ids.contains) ?? false)
      }
    }
    .padding(.horizontal, 20)
    .padding(.bottom, 16)
  }
}

extension Album {
  fileprivate var whenAndHowLong: String {
    [yearText, songCount > 0 ? count(songCount, "song") : nil].compactMap(\.self)
      .joined(separator: " · ")
  }
}
