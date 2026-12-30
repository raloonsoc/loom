import LoomCore
import SwiftUI

struct AlbumsScreen: View {
  let source: AlbumSource
  @Environment(Library.self) private var library
  /// Another order, once it is chosen.
  @State private var order: AlbumList?

  var body: some View {
    let shown = order.map(AlbumSource.sorted) ?? source
    // Each list starts from its beginning.
    FeedGrid(feed: library.feed(shown)).id(shown)
      .safeAreaBar(edge: .top) {
        if case .sorted(let list) = shown {
          Picker("Order", selection: Binding(get: { list }, set: { order = $0 })) {
            Text("A–Z").tag(AlbumList.name)
            Text("Newest").tag(AlbumList.added)
            Text("Most played").tag(AlbumList.mostPlayed)
          }
          .pickerStyle(.segmented)
          .padding(.horizontal, 20)
          .padding(.bottom, 8)
        }
      }
      .background(Color.page)
      .navigationTitle(title)
      .navigationBarTitleDisplayMode(.inline)
  }

  private var title: String {
    switch source {
    case .sorted: "Albums"
    case .genre(let name): name
    case .decade(let first): "\(String(first))s"
    }
  }
}

private struct FeedGrid: View {
  let feed: AlbumFeed
  @State private var isNearEnd = false

  private struct Place: Equatable {
    let isNearEnd: Bool
    let pages: Int
  }

  var body: some View {
    ScrollView {
      AlbumGrid(albums: feed.albums).padding(.top, 8)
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
}

struct AlbumGrid: View {
  let albums: [Album]
  var hasYears = false

  var body: some View {
    LazyVGrid(
      columns: [GridItem(.adaptive(minimum: 150), spacing: 16, alignment: .top)], spacing: 18
    ) {
      ForEach(albums) { album in
        AlbumTile(album: album, note: hasYears ? album.yearText ?? "" : nil, width: nil)
      }
    }
    .padding(.horizontal, 20)
    .padding(.bottom, 16)
  }
}
