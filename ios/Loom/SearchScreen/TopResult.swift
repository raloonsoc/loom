import LoomCore
import SwiftUI

/// What fits best, larger than the rest.
struct TopResult: View {
  let top: Top
  let play: (Song) -> Void
  @Environment(Actions.self) private var actions
  @Environment(Playback.self) private var playback
  @Environment(\.dynamicTypeSize) private var type

  var body: some View {
    switch top {
    case .artist(let artist):
      card(artist.name, "Artist", cover: artist.coverArt, corner: 46, icon: .user02) {
        actions.open(.artist(artist))
      }
    case .album(let album):
      let note = ["Album", album.artist].compactMap(\.self).joined(separator: " · ")
      card(album.name, note, cover: album.coverArt, icon: .disc3) {
        actions.open(.album(album))
      } play: {
        actions.with(album) { playback.play($0, source: album.name) }
      }
      .contextMenu { AlbumMenu(album: album) }
    case .song(let song):
      card(song.title, "Song · \(song.subtitle)", cover: song.coverArt, icon: song.icon) {
        play(song)
      } play: {
        play(song)
      }
      .contextMenu { SongMenu(song: song) }
    }
  }

  private func card(
    _ title: String, _ note: String, cover: String?, corner: CGFloat = 16, icon: ImageResource,
    open: @escaping () -> Void, play: (() -> Void)? = nil
  ) -> some View {
    // Very large text goes under the cover.
    let layout =
      type.isAccessibilitySize
      ? AnyLayout(VStackLayout(alignment: .leading, spacing: 10))
      : AnyLayout(HStackLayout(spacing: 14))
    return HStack(alignment: type.isAccessibilitySize ? .top : .center, spacing: 14) {
      Button(action: open) {
        layout {
          CoverView(id: cover, size: .medium, corner: corner, icon: icon)
            .frame(width: 92, height: 92)
          VStack(alignment: .leading, spacing: 3) {
            Text(title).font(.loom(.title3, .bold)).lineLimit(2)
            Text(note).font(.loom(.footnote)).foregroundStyle(Color.muted).rowLines()
          }
          .multilineTextAlignment(.leading)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
      }
      if let play {
        Button(action: play) {
          Icon(.play, fixed: 20).foregroundStyle(Color.page).frame(width: 48, height: 48)
            .background(Color.primary, in: .circle)
            .contentShape(.circle)
        }
        .accessibilityLabel("Play \(title)")
      }
    }
    // Each button of a row works on its own.
    .buttonStyle(.plain)
    .padding(12)
    .background(Color.primary.opacity(0.08), in: .rect(cornerRadius: 28))
    .contentShape(.contextMenuPreview, .rect(cornerRadius: 28))
  }
}

struct ArtistTile: View {
  let artist: Artist

  var body: some View {
    NavigationLink(value: Page.artist(artist)) {
      VStack(spacing: 8) {
        CoverView(id: artist.coverArt, size: .medium, corner: 48, icon: .user02)
          .frame(width: 96, height: 96)
        Text(artist.name).font(.loom(.footnote, .semibold)).lineLimit(1)
      }
      .frame(width: 96)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
  }
}
