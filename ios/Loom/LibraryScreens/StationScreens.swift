import LoomCore
import SwiftUI

struct RadioScreen: View {
  @Environment(\.accent) private var accent
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback

  var body: some View {
    Loader(load: library.openStations) { stations, gap in
      List {
        Group {
          if stations?.isEmpty ?? true {
            GapView(
              gap: gap ?? .empty("No radio stations yet. Add them in your server's web interface."))
          }
          ForEach(stations ?? []) { station in
            let isCurrent = playback.current?.id == station.id
            Button {
              playback.play([station], source: "Radio")
            } label: {
              HStack(spacing: 12) {
                CoverView(id: nil, corner: 6, icon: station.icon).frame(width: 44, height: 44)
                Text(station.title).font(.loom(.body, .medium)).lineLimit(1)
                  .foregroundStyle(isCurrent ? accent.color : .primary)
                Spacer(minLength: 0)
                if isCurrent { PlayingMark() }
              }
              .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .playingRow(isCurrent)
          }
        }
        .bareRow()
      }
      .bareList()
    }
    .navigationTitle("Radio")
    .navigationBarTitleDisplayMode(.inline)
  }
}

struct PodcastsScreen: View {
  @Environment(Library.self) private var library
  @State private var newest: [Episode] = []

  var body: some View {
    // Read out here: the list inside the loader does not notice a change that only it reads.
    let newest = newest
    Loader(load: library.openShows) { shows, gap in
      List {
        Group {
          if let shows, !shows.isEmpty {
            if !newest.isEmpty {
              ListTitle("New episodes")
              ForEach(newest) { EpisodeRow(episode: $0.from(shows), source: "New episodes") }
            }
            ListTitle("Shows")
            ForEach(shows) { show in
              NavigationLink(value: Page.show(show)) {
                RowLabel(title: show.title, note: show.description) {
                  CoverView(id: show.coverArt, corner: 6, icon: .mic01)
                }
              }
              .rowLink()
            }
          } else {
            GapView(
              gap: gap
                ?? .empty("No podcasts yet. Subscribe to them in your server's web interface.")
            )
          }
        }
        .bareRow()
      }
      .bareList()
    }
    .navigationTitle("Podcasts")
    .navigationBarTitleDisplayMode(.inline)
    // The shows are enough without them.
    .task { try? await library.openNewEpisodes { self.newest = $0 } }
  }
}

struct ShowScreen: View {
  let show: Show
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openEpisodes(of: show.id, show: $0)
    } page: { (episodes: [Episode]?, gap) in
      List {
        Group {
          if episodes?.isEmpty ?? true {
            GapView(gap: gap ?? .empty("This show has no episodes yet."))
          }
          ForEach(episodes ?? []) { EpisodeRow(episode: $0, source: show.title) }
        }
        .bareRow()
      }
      .bareList()
    }
    .navigationTitle(show.title)
    .navigationBarTitleDisplayMode(.inline)
  }
}

private struct EpisodeRow: View {
  let episode: Episode
  let source: String
  @Environment(Playback.self) private var playback
  @Environment(Actions.self) private var actions

  private static let day = Date.FormatStyle(
    date: .abbreviated, time: .omitted, locale: Locale(identifier: "en_US"))

  var body: some View {
    let day = date(episode.published)?.formatted(Self.day)
    if let song = episode.song {
      SongRow(song: song, note: day ?? song.subtitle) { playback.play([song], source: source) }
    } else {
      Button {
        actions.say("This episode isn't downloaded on the server yet.")
      } label: {
        RowLabel(
          title: episode.title,
          note: [day, "Not downloaded"].compactMap(\.self).joined(separator: " · ")
        ) {
          CoverView(id: nil, corner: 6, icon: .mic01)
        }
        .opacity(0.5)
      }
      .buttonStyle(.plain)
    }
  }
}
