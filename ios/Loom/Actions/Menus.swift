import LoomCore
import SwiftUI

/// The place of a song in a playlist.
struct PlaylistPlace {
  let list: Playlist
  let index: Int
}

struct SongMenu: View {
  let song: Song
  var place: PlaylistPlace?
  @Environment(Actions.self) private var actions
  @Environment(Library.self) private var library
  @Environment(Downloads.self) private var downloads
  @Environment(ForYou.self) private var suggestions

  var body: some View {
    Group {
      if song.isMusic {
        StarButton(isOn: library.starred.contains(song.id)) { actions.toggleStar(song) }
        Divider()
      }
      Button("Play next", image: .play) { actions.playNext([song]) }
      Button("Add to queue", image: .queue01) { actions.addToQueue([song]) }
      if song.isMusic {
        Button("Add to playlist", image: .playListAdd) {
          actions.picked = .init(songs: [song])
        }
        if downloads.wanted[.songs]?.songs.contains(where: { $0.id == song.id }) == true {
          RemoveDownloadButton { actions.removeDownload(song) }
        } else if !downloads.has(song) {
          Button("Download", image: .download) { actions.download(song) }
        }
      }
      if song.albumPage != nil || song.artistPage != nil { Divider() }
      if let id = song.albumPage {
        Button("Go to album", image: .disc3) {
          actions.open(.album(.named(song.album ?? "", id: id)))
        }
      }
      if let id = song.artistPage {
        Button("Go to artist", image: .user02) {
          actions.open(.artist(.named(song.artist ?? "", id: id)))
        }
      }
      if song.isMusic {
        Divider()
        if suggestions.hidden.contains(where: { $0.id == song.id }) {
          Button("Suggest again", image: .refresh) { actions.suggestAgain(song) }
        } else {
          Button("Not interested", image: .notInterested) { actions.hide(song) }
        }
      }
      if let place, !place.list.isReadOnly {
        Divider()
        Button("Remove from \(place.list.name)", image: .delete02, role: .destructive) {
          actions.remove(song, at: place.index, from: place.list)
        }
        .tint(.red)
      }
    }
    // The accent would make them look like the ones that delete.
    .tint(.primary)
  }
}

struct AlbumMenu: View {
  let album: Album
  @Environment(Actions.self) private var actions
  @Environment(Library.self) private var library

  var body: some View {
    Group {
      StarButton(isOn: library.isStarred(album)) { actions.toggleStar(album) }
      Divider()
      Button("Play next", image: .play) { actions.with(album, actions.playNext) }
      Button("Add to queue", image: .queue01) { actions.with(album, actions.addToQueue) }
      Button("Add to playlist", image: .playListAdd) {
        actions.with(album) { actions.picked = .init(songs: $0) }
      }
      DownloadItem(key: .init(kind: .album, id: album.id)) { actions.download(album) }
      if let id = album.artistId {
        Divider()
        Button("Go to artist", image: .user02) {
          actions.open(.artist(.named(album.artist ?? "", id: id)))
        }
      }
    }
    // The accent would make them look like the ones that delete.
    .tint(.primary)
  }
}

struct PlaylistMenu: View {
  /// What only the menu of its own page has.
  struct OwnPage {
    /// Nil when there is nothing to put in order.
    let edit: (() -> Void)?
  }

  let list: Playlist
  var page: OwnPage?
  @Environment(Actions.self) private var actions
  @Environment(Playlists.self) private var playlists

  var body: some View {
    Group {
      Button("Play next", image: .play) { actions.with(list, actions.playNext) }
      Button("Add to queue", image: .queue01) { actions.with(list, actions.addToQueue) }
      DownloadItem(key: .init(kind: .playlist, id: list.id)) { actions.download(list) }
      if !list.isReadOnly {
        if let page {
          if let edit = page.edit { Button("Edit songs", image: .grip, action: edit) }
        } else {
          Button("Add songs", image: .add01) { actions.findSongs() }
        }
        Divider()
        if playlists.canChangeCovers {
          Button("Change cover", image: .paintBoard) { actions.covering = list }
          Button("Use automatic cover", image: .refresh) {
            actions.setCover(of: list, to: nil)
          }
        }
        Button("Rename", image: .listView) { actions.naming = .old(list) }
        Button("Delete playlist", image: .delete02, role: .destructive) {
          actions.deleting = list
        }
        .tint(.red)
      }
    }
    // The accent would make them look like the ones that delete.
    .tint(.primary)
  }
}

/// Brings a list to the phone or takes it away.
private struct DownloadItem: View {
  let key: DownloadList.Key
  let start: () -> Void
  @Environment(Actions.self) private var actions
  @Environment(Downloads.self) private var downloads

  var body: some View {
    if downloads.progress[key] == nil {
      Button("Download", image: .download, action: start)
    } else {
      RemoveDownloadButton { actions.removeDownload(key) }
    }
  }
}

struct RemoveDownloadButton: View {
  let remove: () -> Void

  var body: some View {
    Button("Remove download", image: .delete02, action: remove).tint(.primary)
  }
}

/// Opens a menu.
struct MoreButton<Items: View>: View {
  let label: String
  var color = Color.muted
  var size: CGFloat = 40
  @ViewBuilder let items: Items

  var body: some View {
    Menu {
      items
    } label: {
      Icon(.moreHorizontal).foregroundStyle(color)
        .frame(width: size, height: max(size, 44)).contentShape(.rect)
    }
    .accessibilityLabel(label)
  }
}

struct StarButton: View {
  let isOn: Bool
  let toggle: () -> Void
  @Environment(\.self) private var values

  private var filled: UIImage {
    let heart = UIImage(resource: .favouriteFilled)
      .withTintColor(
        UIColor(Color(Color.heart.resolve(in: values))), renderingMode: .alwaysOriginal)
    // SwiftUI would draw the file of the icon, which is black, so it gets a picture of it.
    return UIGraphicsImageRenderer(size: heart.size).image { _ in heart.draw(at: .zero) }
      .withRenderingMode(.alwaysOriginal)
  }

  var body: some View {
    Button(action: toggle) {
      Label {
        Text(isOn ? "Remove from favorites" : "Add to favorites")
      } icon: {
        if isOn {
          // Menus and bars only keep the color of a picture that brings its own.
          Image(uiImage: filled)
        } else {
          Image(.favourite)
        }
      }
    }
    .tint(isOn ? .heart : .primary)
    .sensoryFeedback(.selection, trigger: isOn)
  }
}
