import LoomCore
import SwiftUI

extension CGFloat {
  /// Of the cover of a row.
  static let rowCorner: CGFloat = 12
}

struct ArtistRow: View {
  let artist: Artist
  var note: String?

  var body: some View {
    NavigationLink(value: Page.artist(artist)) {
      RowLabel(title: artist.name, note: note) {
        CoverView(id: artist.coverArt, corner: 22, icon: .user02)
      }
    }
    .rowLink()
  }
}

struct AlbumRow: View {
  let album: Album
  /// Some song of it plays.
  var isPlaying = false
  @Environment(Downloads.self) private var downloads

  var body: some View {
    let key = DownloadList.Key(kind: .album, id: album.id)
    HStack(spacing: 0) {
      NavigationLink(value: Page.album(album)) {
        RowLabel(
          title: album.name, note: album.artist,
          isDownloaded: downloads.progress[key]?.isComplete ?? false, isPlaying: isPlaying
        ) {
          CoverView(id: album.coverArt, corner: .rowCorner, icon: .disc3)
        }
      }
      .rowLink()
      MoreButton(label: "Options for \(album.name)") { AlbumMenu(album: album) }
    }
    .playingRow(isPlaying)
    .contextMenu { AlbumMenu(album: album) }
  }
}

struct PlaylistLabel: View {
  let list: Playlist
  @Environment(Downloads.self) private var downloads

  var body: some View {
    let key = DownloadList.Key(kind: .playlist, id: list.id)
    let length = list.duration > 0 ? hours(list.duration) : nil
    RowLabel(
      title: list.name,
      note: [count(list.songCount, "song"), length].compactMap(\.self).joined(separator: " · "),
      isDownloaded: downloads.progress[key]?.isComplete ?? false, side: 56
    ) {
      CoverView(id: list.coverArt, corner: 16, icon: .playlist01)
    }
  }
}

struct RowLabel<Cover: View>: View {
  let title: String
  let note: String?
  var isDownloaded = false
  var isPlaying = false
  /// At its end.
  var end: String?
  var side: CGFloat = 44
  @ViewBuilder let cover: Cover
  @Environment(\.accent) private var accent

  var body: some View {
    HStack(spacing: 12) {
      cover.frame(width: side, height: side)
      VStack(alignment: .leading, spacing: 1) {
        Text(title).font(.loom(.body, .medium))
          .foregroundStyle(isPlaying ? accent.color : .primary)
        if let note {
          HStack(spacing: 4) {
            if isDownloaded { DownloadedMark() }
            Text(note)
          }
          .font(.loom(.subheadline))
          .foregroundStyle(Color.muted)
        }
      }
      .rowLines()
      Spacer(minLength: 0)
      if let end {
        Text(end).font(.loom(.caption, .semibold)).foregroundStyle(Color.muted).lineLimit(1)
          .fixedSize()
      }
      if isPlaying { PlayingMark() }
    }
    .contentShape(.rect)
  }
}

/// The artists and albums among other things.
struct ArtistsAndAlbums: View {
  let found: SearchResult

  var body: some View {
    if !found.artists.isEmpty {
      ListTitle("Artists")
      ForEach(found.artists) { ArtistRow(artist: $0, note: "Artist") }
    }
    if !found.albums.isEmpty {
      ListTitle("Albums")
      ForEach(found.albums) { AlbumRow(album: $0) }
    }
  }
}

struct ListTitle: View {
  let text: String

  init(_ text: String) { self.text = text }

  var body: some View {
    Text(text).font(.loom(.title3, .bold)).padding(.top, 10).accessibilityAddTraits(.isHeader)
  }
}

struct PlayButtons: View {
  let songs: [Song]
  let source: String
  @Environment(Playback.self) private var playback

  var body: some View {
    PlayPair(other: "Shuffle") {
      playback.play(songs, source: source)
    } start: {
      playback.shuffle(songs, source: source)
    }
    .disabled(songs.isEmpty)
  }
}

/// To play in order, or some `other` way.
struct PlayPair: View {
  let other: LocalizedStringKey
  let play: () -> Void
  let start: () -> Void

  var body: some View {
    HStack(spacing: 10) {
      Button(action: play) { label("Play", .play) }
        .buttonStyle(.glassProminent)
        .tint(.primary)
        .foregroundStyle(Color.page)
      Button(action: start) { label(other, .shuffle) }
        .buttonStyle(.glass)
        .tint(.primary)
    }
    // The style of the labels of a list gives another color to the icon.
    .labelStyle(.titleAndIcon)
    .labelIconToTitleSpacing(8)
    .font(.loom(.body, .semibold))
    .lineLimit(1)
    .minimumScaleFactor(0.6)
    .controlSize(.large)
  }

  private func label(_ text: LocalizedStringKey, _ icon: ImageResource) -> some View {
    ViewThatFits(in: .horizontal) {
      Label(text, icon: icon)
      Label(text, icon: icon).labelStyle(.iconOnly)
    }
    .frame(maxWidth: .infinity)
  }
}

private struct RowLines: ViewModifier {
  @Environment(\.dynamicTypeSize) private var type

  func body(content: Content) -> some View {
    content.lineLimit(type.isAccessibilitySize ? 2 : 1).multilineTextAlignment(.leading)
  }
}

extension View {
  /// One line for each text of a row, or two when only a few letters fit.
  func rowLines() -> some View { modifier(RowLines()) }

  /// A link in a row, without the look of one.
  func rowLink() -> some View {
    buttonStyle(.plain).navigationLinkIndicatorVisibility(.hidden)
  }

  /// A row of a list that looks like the page.
  func bareRow() -> some View {
    listRowBackground(Color.clear)
      .listRowSeparator(.hidden)
      .listRowInsets(.init(top: 5, leading: 20, bottom: 5, trailing: 20))
  }

  /// A row that decides its own margins, from edge to edge.
  func wideRow() -> some View { listRowInsets(.init()) }

  func bareList(on page: Color = .page) -> some View {
    listStyle(.plain).scrollContentBackground(.hidden).background(page)
  }
}
