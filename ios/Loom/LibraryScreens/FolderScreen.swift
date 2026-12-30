import LoomCore
import SwiftUI

struct FolderScreen: View {
  let folder: Folder

  var body: some View {
    FolderList(folder: folder)
      .background(Color.page)
      .navigationTitle(folder.name)
      .navigationBarTitleDisplayMode(.inline)
  }
}

struct FolderList: View {
  /// Nil for the folders everything else is in.
  let folder: Folder?
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback

  var body: some View {
    let name = folder?.name ?? "Folders"
    Loader {
      try await library.openFolder(folder?.id, show: $0)
    } page: { (inside: FolderContents?, gap) in
      let songs = inside?.songs ?? []
      List {
        Group {
          if !songs.isEmpty { PlayButtons(songs: songs, source: name).padding(.bottom, 6) }
          if inside?.isEmpty ?? true {
            GapView(gap: gap ?? .empty("This folder is empty."))
          }
          ForEach(inside?.folders ?? []) { folder in
            NavigationLink(value: Page.folder(folder)) {
              Label {
                Text(folder.name).font(.loom(.body, .medium)).lineLimit(1)
              } icon: {
                Icon(.folder01).foregroundStyle(Color.muted)
              }
              .padding(.vertical, 8)
            }
          }
          ForEach(Array(songs.enumerated()), id: \.offset) { index, song in
            SongRow(song: song) { playback.play(songs, from: index, source: name) }
          }
        }
        .bareRow()
      }
      .bareList(on: .clear)
    }
  }
}
