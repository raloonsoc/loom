import LoomCore
import SwiftUI

struct AlbumScreen: View {
  /// As it came in a list, without its songs.
  let album: Album
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.open(album, show: $0)
    } page: { whole, gap in
      AlbumPage(album: whole ?? album, gap: gap ?? .empty("This album has no songs."))
    }
  }
}

/// The page takes the tone of the cover.
private struct AlbumPage: View {
  let album: Album
  let gap: Gap
  @Environment(Library.self) private var library
  @Environment(Actions.self) private var actions
  @Environment(Covers.self) private var covers
  @State private var tint = Tint(nil)

  var body: some View {
    SongsPage(title: album.name, songs: album.songs, album: album, gap: gap, page: tint.page) {
      AlbumHead(album: album, page: tint.page).wideRow()
    } options: {
      StarButton(isOn: library.isStarred(album)) { actions.toggleStar(album) }
      Menu("Album options", image: .moreHorizontal) { AlbumMenu(album: album) }
    }
    .environment(\.accent, tint.accent)
    .task(id: album.coverArt) {
      guard let cover = album.coverArt, let colors = await covers.colors(cover) else { return }
      withAnimation(.easeInOut(duration: 0.4)) { tint = Tint(colors) }
    }
  }
}

/// The cover from edge to edge, that turns into the page under the title.
private struct AlbumHead: View {
  let album: Album
  let page: Color
  @Environment(Actions.self) private var actions

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Text(album.name).font(.loom(.largeTitle, .bold)).tracking(-0.95).lineLimit(4)
        .accessibilityAddTraits(.isHeader)
      facts.font(.loom(.callout)).foregroundStyle(Color.muted).padding(.top, 4)
      HStack(spacing: 10) {
        PlayButtons(songs: album.songs, source: album.name)
        if !album.songs.isEmpty {
          DownloadButton(key: .init(kind: .album, id: album.id)) { actions.download(album) }
        }
      }
      .padding(.top, 16)
    }
    .padding(.horizontal, 20)
    .padding(.bottom, 14)
    .padding(.top, Self.titleTop)
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(alignment: .top) { cover }
  }

  private var cover: some View {
    Color.clear
      .frame(height: Self.high)
      .overlay {
        CoverView(id: album.coverArt, size: .large, corner: 0, icon: .disc3, iconScale: 0.24)
          .scaledToFill()
      }
      .clipped()
      .overlay { fade }
      // It grows when it is pulled, so nothing is seen over it.
      .visualEffect { cover, place in
        let pulled = max(place.frame(in: .scrollView).minY, 0)
        return cover.scaleEffect((Self.high + pulled) / Self.high, anchor: .bottom)
      }
  }

  private var facts: Text {
    let songs = album.songs
    var rest = [album.yearText].compactMap(\.self)
    if !songs.isEmpty {
      rest += [count(songs.count, "song"), hours(songs.reduce(0) { $0 + $1.duration })]
    }
    let more = Text(rest.joined(separator: " · "))
    guard let artist = album.artist else { return more }
    let who = Text(artist).font(.loom(.callout, .semibold)).foregroundStyle(Color.primary)
    return rest.isEmpty ? who : Text("\(who) · \(more)")
  }

  private var fade: some View {
    LinearGradient(
      stops: [
        .init(color: page.opacity(0.5), location: 0), .init(color: page.opacity(0), location: 0.25),
        .init(color: page.opacity(0), location: 0.45),
        .init(color: page.opacity(0.4), location: 0.6),
        .init(color: page.opacity(0.84), location: 0.74), .init(color: page, location: 0.94),
      ], startPoint: .top, endPoint: .bottom)
  }

  private nonisolated static let high: CGFloat = 400
  private static let titleTop: CGFloat = 286
}
