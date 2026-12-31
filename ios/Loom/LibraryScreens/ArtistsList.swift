import LoomCore
import SwiftUI

struct ArtistsList: View {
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
      .bareList(on: .clear)
    }
  }
}
