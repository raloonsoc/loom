import LoomCore
import SwiftUI

/// The last albums that were played, side by side.
struct RecentAlbums: View {
  let albums: [Album]
  @Environment(\.dynamicTypeSize) private var type

  var body: some View {
    // Very large text needs the whole width.
    let columns = type.isAccessibilitySize ? 1 : 2
    LazyVGrid(
      columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: columns), spacing: 8
    ) {
      ForEach(albums) { album in
        NavigationLink(value: Page.album(album)) { label(album) }
          .buttonStyle(.plain)
          .contextMenu { AlbumMenu(album: album) }
      }
    }
    .padding(.horizontal, 20)
  }

  private func label(_ album: Album) -> some View {
    HStack(spacing: 10) {
      CoverView(id: album.coverArt, corner: 14, icon: .disc3).frame(width: 46, height: 46)
      VStack(alignment: .leading, spacing: 1) {
        Text(album.name).font(.loom(14, relativeTo: .subheadline, .semibold))
        Text(album.artist ?? "").font(.loom(.footnote)).foregroundStyle(Color.muted)
      }
      .lineLimit(1)
      Spacer(minLength: 0)
    }
    .padding(7)
    .frame(minHeight: 60)
    .background(Color.primary.opacity(0.08), in: .rect(cornerRadius: 20))
    .contentShape(.rect(cornerRadius: 20))
    .contentShape(.contextMenuPreview, .rect(cornerRadius: 20))
  }
}
