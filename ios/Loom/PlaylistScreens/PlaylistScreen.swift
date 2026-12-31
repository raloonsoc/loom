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
    let known = playlists.all?.first { $0.id == playlist.id }
    let list = known ?? playlist
    let inside = playlists.opened[playlist.id]
    let songs = inside?.songs ?? []
    // A downloaded one may be opened before knowing if it has a cover.
    let pictures = (known ?? inside ?? playlist).pictures(songs)
    SongsPage(
      title: list.name, songs: songs, playlist: list,
      gap: inside == nil ? gap : .empty("This playlist is empty."), page: .clear
    ) {
      SongsHead(
        title: list.name, facts: facts(list, songs), songs: songs,
        download: DownloadButton(key: .init(kind: .playlist, id: list.id)) {
          actions.download(list)
        }
      ) {
        PlaylistCover(pictures: pictures)
      }
    } options: {
    }
    .lit(by: .covers(pictures))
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

/// One cover, or four in a square.
private struct PlaylistCover: View {
  let pictures: [String]

  private static let corner: CGFloat = 26

  var body: some View {
    if pictures.count == 4 {
      Grid(horizontalSpacing: 0, verticalSpacing: 0) {
        GridRow {
          quarter(0)
          quarter(1)
        }
        GridRow {
          quarter(2)
          quarter(3)
        }
      }
      .clipShape(.rect(cornerRadius: Self.corner))
    } else {
      CoverView(id: pictures.first, size: .large, corner: Self.corner, icon: .playlist01)
    }
  }

  private func quarter(_ place: Int) -> some View {
    CoverView(id: pictures[place], corner: 0)
  }
}
