import LoomCore
import SwiftUI

struct ArtistsScreen: View {
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openArtists(show: $0)
    } page: { groups, gap in
      List {
        if let groups, !groups.isEmpty {
          ForEach(groups, id: \.self) { group in
            Section(group.name) {
              ForEach(group.artists) { artist in
                ArtistRow(
                  artist: artist,
                  note: artist.albumCount > 0 ? count(artist.albumCount, "album") : nil)
              }
              .bareRow()
            }
            .sectionIndexLabel(group.name)
          }
        } else {
          GapView(gap: gap ?? .empty("No artists yet.")).bareRow()
        }
      }
      .bareList()
    }
    .navigationTitle("Artists")
    .navigationBarTitleDisplayMode(.inline)
  }
}

struct ArtistScreen: View {
  /// As it came in a list, without its albums.
  let artist: Artist
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback
  @Environment(Actions.self) private var actions
  @State private var top: [Song] = []

  var body: some View {
    Loader {
      try await library.openArtist(artist.id, show: $0)
    } page: { whole, gap in
      ScrollView {
        VStack(alignment: .leading, spacing: 0) {
          head(whole)
          if let gap { GapView(gap: gap) }
          if !top.isEmpty { topSongs }
          let albums = whole?.albums ?? []
          releases("Albums", albums.filter { !$0.isShort })
          releases("Singles & EPs", albums.filter(\.isShort))
        }
      }
      .background(Color.page)
    }
    .navigationTitle(artist.name)
    .navigationBarTitleDisplayMode(.inline)
    .toolbar(removing: .title)
    .toolbar {
      StarButton(isOn: library.starred.contains(artist.id)) { actions.toggleStar(artist) }
    }
    // Without them, the page is still complete.
    .task { try? await library.openTopSongs(of: artist) { top = $0 } }
  }

  private func head(_ whole: Artist?) -> some View {
    VStack(spacing: 2) {
      CoverView(id: (whole ?? artist).coverArt, size: .medium, corner: 80, icon: .user02)
        .frame(width: 160, height: 160)
      Text(artist.name).font(.loom(.title2, .bold)).multilineTextAlignment(.center).padding(
        .top, 12
      )
      .accessibilityAddTraits(.isHeader)
      if let whole {
        Text(count(whole.albums.count, "release")).font(.loom(.subheadline)).foregroundStyle(
          Color.muted)
      }
    }
    .frame(maxWidth: .infinity)
    .padding(.horizontal, 20)
  }

  @ViewBuilder private var topSongs: some View {
    Heading(title: "Top songs")
    ForEach(Array(top.enumerated()), id: \.offset) { index, song in
      SongRow(song: song, note: song.album) {
        playback.play(top, from: index, source: artist.name)
      }
      .padding(.horizontal, 20)
      .padding(.vertical, 5)
    }
  }

  @ViewBuilder private func releases(_ title: String, _ albums: [Album]) -> some View {
    if !albums.isEmpty {
      Heading(title: title)
      AlbumGrid(albums: albums, hasYears: true)
    }
  }
}
