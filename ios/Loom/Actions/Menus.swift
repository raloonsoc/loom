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

  var body: some View {
    Button("Play next", systemImage: "text.insert") { actions.with(list, actions.playNext) }
    Button("Add to queue", systemImage: "text.append") { actions.with(list, actions.addToQueue) }
    if !list.isReadOnly {
      Button("Add songs", systemImage: "plus") { actions.findSongs() }
      Divider()
      Button("Rename", systemImage: "pencil") { actions.naming = .old(list) }
      Button("Delete playlist", systemImage: "trash", role: .destructive) {
        actions.deleting = list
      }
    }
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
