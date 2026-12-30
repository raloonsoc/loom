import LoomCore
import SwiftUI

struct PlaylistScreen: View {
  /// As it came in a list, without its songs.
  let playlist: Playlist
  @Environment(Playlists.self) private var playlists
  @Environment(Actions.self) private var actions
  @State private var problem: String?
  @State private var attempt = 0

  /// When any of it changes, the songs are read again.
  private struct Version: Equatable {
    let attempt: Int
    let changed: String?
    let songs: Int
  }

  var body: some View {
    let list = playlists.all?.first { $0.id == playlist.id } ?? playlist
    let inside = playlists.opened[playlist.id]
    let songs = inside?.songs ?? []
    SongsPage(
      title: list.name, songs: songs, playlist: list,
      gap: inside == nil ? gap : .empty("This playlist is empty.")
    ) {
      SongsHead(
        title: list.name, facts: facts(list, songs), songs: songs,
        download: DownloadButton(key: .init(kind: .playlist, id: list.id)) {
          actions.download(list)
        }
      ) {
        CoverView(id: list.coverArt, size: .large, corner: 16, icon: .playlist01)
      }
    } options: {
      Menu("Playlist options", image: .moreHorizontal) { PlaylistMenu(list: list) }
    }
    .task(id: Version(attempt: attempt, changed: list.changed, songs: list.songCount)) {
      problem = nil
      do { try await playlists.open(list.id) } catch { problem = error.friendly }
    }
  }

  private var gap: Gap { problem.map { .failed($0) { attempt += 1 } } ?? .loading }

  private func facts(_ list: Playlist, _ songs: [Song]) -> [String] {
    let seconds = songs.reduce(0) { $0 + $1.duration }
    return [
      count(songs.isEmpty ? list.songCount : songs.count, "song"),
      hours(seconds > 0 ? seconds : list.duration),
    ]
  }
}
