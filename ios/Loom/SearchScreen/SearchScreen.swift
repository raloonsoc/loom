import LoomCore
import SwiftUI

struct SearchScreen: View {
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback
  @Environment(Actions.self) private var actions
  @State private var search: Search
  @State private var words = ""
  @State private var filter = Filter.all
  @State private var attempt = 0
  @FocusState private var isTyping: Bool

  /// What is shown.
  private enum Filter: String, CaseIterable { case all, songs, albums, artists }

  /// When any of it changes, it is looked for again.
  private struct Asked: Equatable {
    let words: String
    let attempt: Int
    let catalog: Int?
  }

  /// When any of it changes, the list starts again.
  private struct Shown: Equatable {
    let words: String
    let filter: Filter
  }

  init(_ library: Library) { _search = State(initialValue: Search(library)) }

  var body: some View {
    ScrollViewReader { list in
      List {
        Group {
          Color.clear.frame(height: 0).wideRow().id(Self.top)
          let found = search.found.result
          if found.isEmpty {
            if let gap { GapView(gap: gap) }
          } else {
            results(found)
          }
        }
        .bareRow()
      }
      .bareList(on: .clear)
      .environment(\.defaultMinListRowHeight, 0)
      .scrollDismissesKeyboard(.immediately)
      .onChange(of: Shown(words: words, filter: filter)) { list.scrollTo(Self.top, anchor: .top) }
    }
    .safeAreaBar(edge: .top) { if !asked.isEmpty { filters } }
    .background { Glow() }
    .navigationTitle("Search")
    .toolbarTitleDisplayMode(.inlineLarge)
    .searchable(text: $words, prompt: "Songs, artists, albums")
    .searchFocused($isTyping)
    .autocorrectionDisabled()
    .textInputAutocapitalization(.never)
    .task(id: attempt) { await library.openCatalog() }
    .task(id: actions.wantsSearch) {
      guard actions.wantsSearch else { return }
      actions.wantsSearch = false
      isTyping = true
    }
    .task(
      id: Asked(words: words, attempt: attempt, catalog: library.index?.catalog.readAt)
    ) { await search.look(for: words) }
  }

  private var asked: String { words.trimmingCharacters(in: .whitespacesAndNewlines) }

  private var gap: Gap? {
    if asked.isEmpty { return nil }
    if let error = search.error { return .failed(error.friendly) { attempt += 1 } }
    return search.isBusy ? .loading : .empty("Nothing found for “\(asked)”.")
  }

  private var filters: some View {
    ScrollView(.horizontal) {
      HStack(spacing: 8) {
        ForEach(Filter.allCases, id: \.self) { one in
          let isOn = one == filter
          Button {
            filter = one
          } label: {
            Text(one.rawValue.capitalized).font(.loom(.subheadline, .semibold))
              .foregroundStyle(isOn ? Color.page : .primary)
              .padding(.horizontal, 16)
              .frame(minHeight: 44)
              .background(Color.primary.opacity(isOn ? 1 : 0.1), in: .capsule)
              .contentShape(.capsule)
          }
          .buttonStyle(.plain)
          .accessibilityAddTraits(isOn ? .isSelected : [])
        }
      }
    }
    .contentMargins(.horizontal, 20, for: .scrollContent)
    .scrollIndicators(.hidden)
    .padding(.vertical, 6)
  }

  @ViewBuilder private func results(_ found: SearchResult) -> some View {
    switch filter {
    case .all: everything(found)
    case .songs where !found.songs.isEmpty:
      ForEach(Array(found.songs.enumerated()), id: \.element.id) { row($1, at: $0, in: found) }
    case .albums where !found.albums.isEmpty: ForEach(found.albums) { AlbumRow(album: $0) }
    case .artists where !found.artists.isEmpty: ForEach(found.artists) { ArtistRow(artist: $0) }
    default:
      GapView(
        gap: search.isBusy ? .loading : .empty("No \(filter.rawValue) found for “\(asked)”."))
    }
  }

  @ViewBuilder private func everything(_ found: SearchResult) -> some View {
    let top = found.top(for: asked)
    if let top {
      Heading(title: "Top result").wideRow()
      TopResult(top: top) { play(found, from: found.songs.firstIndex(of: $0) ?? 0) }
    }
    // What is the top result is not repeated under it.
    let songs = Array(found.songs.enumerated()).filter { .song($1) != top }
    let artists = found.artists.filter { .artist($0) != top }
    let albums = found.albums.filter { .album($0) != top }
    if !songs.isEmpty {
      let hasMore = songs.count > Self.firstSongs
      Heading(title: "Songs", showAll: hasMore ? { filter = .songs } : nil).wideRow()
      ForEach(songs.prefix(Self.firstSongs), id: \.element.id) { row($1, at: $0, in: found) }
    }
    if !artists.isEmpty {
      TileRow(title: "Artists") { ForEach(artists) { ArtistTile(artist: $0) } }.wideRow()
    }
    if !albums.isEmpty {
      TileRow(title: "Albums") { ForEach(albums) { AlbumTile(album: $0) } }.wideRow()
    }
  }

  private func row(_ song: Song, at index: Int, in found: SearchResult) -> some View {
    SongRow(song: song) { play(found, from: index) }
  }

  private func play(_ found: SearchResult, from index: Int) {
    isTyping = false
    playback.play(found.songs, from: index, source: "Search")
  }

  private static let top = "top"
  /// How many are shown with everything else.
  private static let firstSongs = 4
}
