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
    if song.isMusic {
      StarButton(isOn: library.starred.contains(song.id)) { actions.toggleStar(song) }
      Divider()
    }
    Button("Play next", systemImage: "text.insert") { actions.playNext([song]) }
    Button("Add to queue", systemImage: "text.append") { actions.addToQueue([song]) }
    if song.isMusic {
      Button("Add to playlist", systemImage: "music.note.list") {
        actions.picked = .init(songs: [song])
      }
      if downloads.wanted[.songs]?.songs.contains(where: { $0.id == song.id }) == true {
        RemoveDownloadButton { actions.removeDownload(song) }
      } else if !downloads.has(song) {
        Button("Download", systemImage: "arrow.down.circle") { actions.download(song) }
      }
    }
    if song.albumPage != nil || song.artistPage != nil { Divider() }
    if let id = song.albumPage {
      Button("Go to album", systemImage: "square.stack") {
        actions.open(.album(.named(song.album ?? "", id: id)))
      }
    }
    if let id = song.artistPage {
      Button("Go to artist", systemImage: "music.microphone") {
        actions.open(.artist(.named(song.artist ?? "", id: id)))
      }
    }
    if song.isMusic {
      Divider()
      if suggestions.hidden.contains(where: { $0.id == song.id }) {
        Button("Suggest again", systemImage: "hand.thumbsup") { actions.suggestAgain(song) }
      } else {
        Button("Not interested", systemImage: "hand.thumbsdown") { actions.hide(song) }
      }
    }
    if let place, !place.list.isReadOnly {
      Divider()
      Button("Remove from \(place.list.name)", systemImage: "minus.circle", role: .destructive) {
        actions.remove(song, at: place.index, from: place.list)
      }
    }
  }
}

struct AlbumMenu: View {
  let album: Album
  @Environment(Actions.self) private var actions
  @Environment(Library.self) private var library

  var body: some View {
    StarButton(isOn: library.isStarred(album)) { actions.toggleStar(album) }
    Divider()
    Button("Play next", systemImage: "text.insert") { actions.with(album, actions.playNext) }
    Button("Add to queue", systemImage: "text.append") { actions.with(album, actions.addToQueue) }
    Button("Add to playlist", systemImage: "music.note.list") {
      actions.with(album) { actions.picked = .init(songs: $0) }
    }
    DownloadItem(key: .init(kind: .album, id: album.id)) { actions.download(album) }
    if let id = album.artistId {
      Divider()
      Button("Go to artist", systemImage: "music.microphone") {
        actions.open(.artist(.named(album.artist ?? "", id: id)))
      }
    }
  }
}

struct PlaylistMenu: View {
  let list: Playlist
  @Environment(Actions.self) private var actions
  @Environment(Playlists.self) private var playlists

  var body: some View {
    Button("Play next", systemImage: "text.insert") { actions.with(list, actions.playNext) }
    Button("Add to queue", systemImage: "text.append") { actions.with(list, actions.addToQueue) }
    DownloadItem(key: .init(kind: .playlist, id: list.id)) { actions.download(list) }
    if !list.isReadOnly {
      Button("Add songs", systemImage: "plus") { actions.findSongs() }
      Divider()
      if playlists.canChangeCovers {
        Button("Change cover", systemImage: "photo") { actions.covering = list }
        Button("Use automatic cover", systemImage: "arrow.counterclockwise") {
          actions.setCover(of: list, to: nil)
        }
      }
      Button("Rename", systemImage: "pencil") { actions.naming = .old(list) }
      Button("Delete playlist", systemImage: "trash", role: .destructive) {
        actions.deleting = list
      }
    }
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
      Button("Download", systemImage: "arrow.down.circle", action: start)
    } else {
      RemoveDownloadButton { actions.removeDownload(key) }
    }
  }
}

struct RemoveDownloadButton: View {
  let remove: () -> Void

  var body: some View {
    Button("Remove download", systemImage: "xmark.circle", action: remove)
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
      Image(systemName: "ellipsis").foregroundStyle(color)
        .frame(width: size, height: max(size, 44)).contentShape(.rect)
    }
    .accessibilityLabel(label)
  }
}

struct StarButton: View {
  let isOn: Bool
  let toggle: () -> Void

  var body: some View {
    Button(action: toggle) {
      Label {
        Text(isOn ? "Remove from favorites" : "Add to favorites")
      } icon: {
        if isOn {
          // Menus and bars only keep the color of a symbol that brings its own.
          Image(systemName: "heart.fill").symbolRenderingMode(.palette)
            .foregroundStyle(Color.heart)
        } else {
          Image(systemName: "heart")
        }
      }
    }
    .tint(isOn ? .heart : nil)
    .sensoryFeedback(.selection, trigger: isOn)
  }
}
