import LoomCore
import SwiftUI

struct ArtistRow: View {
  let artist: Artist
  var note: String?

  var body: some View {
    LinkRow(title: artist.name, note: note, page: .artist(artist)) {
      CoverView(id: artist.coverArt, corner: 22, icon: "person.fill")
    }
  }
}

struct AlbumRow: View {
  let album: Album
  /// At its end.
  var note: String?

  var body: some View {
    LinkRow(title: album.name, note: album.artist, end: note, page: .album(album)) {
      CoverView(id: album.coverArt, corner: 6)
    }
  }
}

private struct LinkRow<Cover: View>: View {
  let title: String
  let note: String?
  var end: String?
  let page: Page
  @ViewBuilder let cover: Cover

  var body: some View {
    NavigationLink(value: page) {
      HStack(spacing: 12) {
        cover.frame(width: 44, height: 44)
        VStack(alignment: .leading, spacing: 1) {
          Text(title).font(.body.weight(.medium))
          if let note { Text(note).font(.subheadline).foregroundStyle(Color.muted) }
        }
        .lineLimit(1)
        Spacer(minLength: 0)
        if let end {
          Text(end).font(.caption.weight(.semibold)).foregroundStyle(Color.muted).lineLimit(1)
            .fixedSize()
        }
      }
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .navigationLinkIndicatorVisibility(.hidden)
  }
}

struct PlayButtons: View {
  let songs: [Song]
  let source: String
  @Environment(Playback.self) private var playback

  var body: some View {
    HStack(spacing: 10) {
      Button {
        playback.play(songs, source: source)
      } label: {
        Label("Play", systemImage: "play.fill").frame(maxWidth: .infinity)
      }
      .buttonStyle(.glassProminent)
      .foregroundStyle(Color.page)
      Button {
        playback.shuffle(songs, source: source)
      } label: {
        Label("Shuffle", systemImage: "shuffle").frame(maxWidth: .infinity)
      }
      .buttonStyle(.glass)
    }
    // The style of the labels of a list gives another color to the icon.
    .labelStyle(.titleAndIcon)
    .fontWeight(.semibold)
    .controlSize(.large)
    .disabled(songs.isEmpty)
  }
}

extension View {
  /// A row of a list that looks like the page.
  func bareRow() -> some View {
    listRowBackground(Color.clear)
      .listRowSeparator(.hidden)
      .listRowInsets(.init(top: 5, leading: 20, bottom: 5, trailing: 20))
  }

  func bareList() -> some View {
    listStyle(.plain).scrollContentBackground(.hidden).background(Color.page)
  }
}
