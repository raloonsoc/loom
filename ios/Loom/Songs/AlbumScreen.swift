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
      AlbumHead(album: album, page: tint.page).padding(.bottom, 14).wideRow()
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

private struct AlbumHead: View {
  let album: Album
  let page: Color
  @Environment(Actions.self) private var actions

  var body: some View {
    PictureHead(title: album.name, picture: album.coverArt, icon: .disc3, page: page) {
      facts
    } buttons: {
      PlayButtons(songs: album.songs, source: album.name)
      if !album.songs.isEmpty {
        DownloadButton(key: .init(kind: .album, id: album.id)) { actions.download(album) }
      }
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
}
