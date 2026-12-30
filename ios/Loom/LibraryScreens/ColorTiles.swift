import LoomCore
import SwiftUI

struct GenresScreen: View {
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openGenres(show: $0)
    } page: { genres, gap in
      ColorTiles(
        tiles: (genres ?? []).map {
          ColorTiles.Tile(name: $0.name, albums: $0.albumCount, source: .genre($0.name))
        }, gap: gap ?? .empty("No genres yet."))
    }
    .navigationTitle("Genres")
  }
}

struct YearsScreen: View {
  @Environment(Library.self) private var library
  @State private var isRead = false
  @State private var attempt = 0

  var body: some View {
    ColorTiles(
      tiles: (library.index?.albums.decades ?? []).map {
        ColorTiles.Tile(
          name: "\(String($0.first))s", albums: $0.albums, source: .decade($0.first))
      }, gap: gap
    )
    .navigationTitle("Years")
    .task(id: attempt) {
      isRead = false
      await library.openCatalog()
      isRead = true
    }
  }

  private var gap: Gap {
    if library.index != nil { return .empty("No album has a release year.") }
    return isRead ? .failed(URLError(.unknown).friendly) { attempt += 1 } : .loading
  }
}

/// Lists of albums, each with the color of its name.
private struct ColorTiles: View {
  struct Tile {
    let name: String
    let albums: Int
    let source: AlbumSource
  }

  let tiles: [Tile]
  /// Shown while there are none.
  let gap: Gap

  var body: some View {
    ScrollView {
      LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 12)], spacing: 12) {
        ForEach(tiles, id: \.name) { tile in
          NavigationLink(value: Page.albums(tile.source)) { look(tile) }.buttonStyle(.plain)
        }
      }
      .padding(.horizontal, 20)
      .padding(.vertical, 8)
      if tiles.isEmpty { GapView(gap: gap) }
    }
    .background(Color.page)
    .navigationBarTitleDisplayMode(.inline)
  }

  private func look(_ tile: Tile) -> some View {
    VStack(alignment: .leading) {
      Text(tile.name).font(.loom(.headline, .semibold)).lineLimit(2)
      Spacer(minLength: 4)
      if tile.albums > 0 {
        Text(count(tile.albums, "album")).font(.loom(.subheadline)).lineLimit(1)
      }
    }
    .foregroundStyle(.white)
    .padding(14)
    .frame(maxWidth: .infinity, minHeight: 92, alignment: .leading)
    .background(
      LinearGradient(
        colors: Self.colors[colorIndex(of: tile.name, among: Self.colors.count)],
        startPoint: .topLeading, endPoint: .bottomTrailing),
      in: .rect(cornerRadius: 14)
    )
    .accessibilityElement(children: .combine)
  }

  /// The ones of the desktop.
  private static let colors = [
    [0x7B8CFF, 0x4B4FD8], [0x2F6F86, 0x163847], [0xF2895C, 0xC2452F], [0x5F6B7A, 0x2B323D],
    [0xB07AD8, 0x6A45B8], [0x3AA0E0, 0x1F63B8], [0x2FB381, 0x13775A], [0x8F3FF0, 0x4A14B0],
    [0xF0567A, 0xB0244F], [0xE8A020, 0xB86A10], [0x45454C, 0x202024], [0x5A9E1A, 0x2F6610],
  ].map { $0.map { Color(rgb: $0) } }
}
