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
  /// It is the one of the library, and not of something in it.
  var isWhole = false
  @Environment(Library.self) private var library
  @Environment(Settings.self) private var settings

  private struct Shown: Hashable {
    let source: AlbumSource
    let layout: Settings.AlbumLayout
  }

  var body: some View {
    let layout = settings.albumLayout
    // Each list starts from its beginning.
    FeedGrid(
      feed: library.feed(source), layout: layout, total: total, order: order, isWhole: isWhole
    )
    .id(Shown(source: source, layout: layout))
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
  let layout: Settings.AlbumLayout
  let total: Int?
  let order: Binding<AlbumList>?
  let isWhole: Bool
  @State private var isNearEnd = false

  private struct Place: Equatable {
    let isNearEnd: Bool
    let pages: Int
  }

  var body: some View {
    ScrollView {
      head
      switch layout {
      case .grid: AlbumGrid(albums: feed.albums)
      case .list: AlbumLines(albums: feed.albums)
      }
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
    // Very large text needs a line for each.
    ViewThatFits(in: .horizontal) {
      HStack(spacing: 18) {
        number
        Spacer(minLength: 0)
        buttons
      }
      VStack(alignment: .leading, spacing: 0) {
        number
        buttons
      }
      .frame(maxWidth: .infinity, alignment: .leading)
    }
    .font(.loom(.subheadline, .medium))
    .lineLimit(1)
    .frame(minHeight: 44)
    .padding(.horizontal, 20)
  }

  @ViewBuilder private var number: some View {
    if let total { Text(count(total, "album")).foregroundStyle(Color.muted) }
  }

  @ViewBuilder private var buttons: some View {
    if isWhole { ShuffleLibraryButton() }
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

private struct ShuffleLibraryButton: View {
  @Environment(Actions.self) private var actions
  /// The library may have to be read first.
  @State private var isStarting = false

  var body: some View {
    Button {
      isStarting = true
      Task {
        await actions.shuffleLibrary().value
        isStarting = false
      }
    } label: {
      Label("Shuffle", icon: .shuffle, 18).labelStyle(.titleAndIcon)
        .frame(minHeight: 44)
        .contentShape(.rect)
    }
    .tint(.primary)
    .disabled(isStarting)
    .accessibilityLabel("Shuffle library")
  }
}

/// How the albums are shown, which is remembered.
struct AlbumLayoutPicker: View {
  @Environment(Settings.self) private var settings
  @Namespace private var row

  var body: some View {
    HStack(spacing: 0) {
      ForEach(Settings.AlbumLayout.allCases, id: \.self) { button($0) }
    }
  }

  private func button(_ layout: Settings.AlbumLayout) -> some View {
    let isOn = layout == settings.albumLayout
    return Button {
      withAnimation(.snappy(duration: 0.25)) { settings.albumLayout = layout }
    } label: {
      Icon(layout.icon, fixed: 19)
        .frame(width: 44, height: 36)
        .background {
          if isOn {
            Capsule().fill(Color.primary.opacity(0.14)).matchedGeometryEffect(id: "pill", in: row)
          }
        }
        .contentShape(.capsule)
    }
    .buttonStyle(.plain)
    .accessibilityLabel(layout.name)
    .accessibilityAddTraits(isOn ? .isSelected : [])
  }
}

extension Settings.AlbumLayout {
  fileprivate var name: LocalizedStringKey {
    switch self {
    case .grid: "Grid"
    case .list: "List"
    }
  }

  fileprivate var icon: ImageResource {
    switch self {
    case .grid: .gridView
    case .list: .listView
    }
  }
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

private struct AlbumLines: View {
  let albums: [Album]
  @Environment(Playback.self) private var playback

  var body: some View {
    let playing = playback.current?.albumId
    LazyVStack(spacing: 10) {
      ForEach(albums) { album in
        AlbumRow(album: album, isPlaying: playing.map(album.ids.contains) ?? false)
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
