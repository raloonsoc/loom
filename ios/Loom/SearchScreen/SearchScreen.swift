import LoomCore
import SwiftUI

struct SearchScreen: View {
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback
  @State private var search: Search
  @State private var words = ""
  @State private var attempt = 0
  @FocusState private var isTyping: Bool

  /// When any of it changes, it is looked for again.
  private struct Asked: Equatable {
    let words: String
    let attempt: Int
    let catalog: Int?
  }

  init(_ library: Library) { _search = State(initialValue: Search(library)) }

  var body: some View {
    ScrollViewReader { list in
      List {
        Group {
          Color.clear.frame(height: 0).listRowInsets(.init()).id(Self.top)
          let found = search.found.result
          if found.isEmpty {
            if let gap { GapView(gap: gap) }
          } else if search.found.songsFirst {
            songs(found.songs)
            others(found)
          } else {
            others(found)
            songs(found.songs)
          }
        }
        .bareRow()
      }
      .bareList()
      .environment(\.defaultMinListRowHeight, 0)
      .scrollDismissesKeyboard(.immediately)
      .onChange(of: words) { list.scrollTo(Self.top, anchor: .top) }
    }
    .navigationTitle("Search")
    .searchable(
      text: $words, placement: .navigationBarDrawer(displayMode: .always),
      prompt: "Songs, artists, albums"
    )
    .searchFocused($isTyping)
    .autocorrectionDisabled()
    .textInputAutocapitalization(.never)
    .task(id: attempt) { await library.openCatalog() }
    .task(
      id: Asked(words: words, attempt: attempt, catalog: library.index?.catalog.readAt)
    ) { await search.look(for: words) }
  }

  private var gap: Gap? {
    let words = words.trimmingCharacters(in: .whitespacesAndNewlines)
    if words.isEmpty { return nil }
    if let error = search.error { return .failed(error.friendly) { attempt += 1 } }
    return search.isBusy ? .loading : .empty("Nothing found for “\(words)”.")
  }

  @ViewBuilder private func others(_ found: SearchResult) -> some View {
    if !found.artists.isEmpty {
      title("Artists")
      ForEach(found.artists) { ArtistRow(artist: $0, note: "Artist") }
    }
    if !found.albums.isEmpty {
      title("Albums")
      ForEach(found.albums) { AlbumRow(album: $0) }
    }
  }

  @ViewBuilder private func songs(_ songs: [Song]) -> some View {
    if !songs.isEmpty {
      title("Songs")
      ForEach(Array(songs.enumerated()), id: \.element.id) { index, song in
        SongRow(song: song) {
          isTyping = false
          playback.play(songs, from: index, source: "Search")
        }
      }
    }
  }

  private func title(_ text: String) -> some View {
    Text(text).font(.title3.bold()).padding(.top, 10).accessibilityAddTraits(.isHeader)
  }

  private static let top = "top"
}
