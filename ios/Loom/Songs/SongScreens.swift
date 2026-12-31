import LoomCore
import SwiftUI

struct MixScreen: View {
  let mix: Mix
  @Environment(ForYou.self) private var suggestions
  @Environment(Actions.self) private var actions

  var body: some View {
    let songs = mix.songs.filter { song in !suggestions.hidden.contains { $0.id == song.id } }
    SongsPage(
      title: mix.name, songs: songs, gap: .empty("Nothing here for now."), page: .clear
    ) {
      SongsHead(title: mix.name, facts: [mix.note, count(songs.count, "song")], songs: songs) {
        MixCover(mix: mix, size: .large, corner: 26)
      }
    } options: {
      if !songs.isEmpty {
        Button("Save as playlist", image: .playListAdd) {
          actions.naming = .new(songs, named: "\(mix.name) · \(Self.day.string(from: .now))")
        }
      }
    }
    .lit(by: mix.light)
  }

  private static let day = {
    let format = DateFormatter()
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "d MMM"
    return format
  }()
}

struct FavoritesScreen: View {
  var body: some View {
    Favorites { found, gap in
      let songs = found?.songs ?? []
      SongsPage(
        title: Self.title, songs: songs, others: found?.withoutSongs, gap: gap, page: .clear
      ) {
        SongsHead(
          title: Self.title, facts: found == nil ? [] : [count(songs.count, "song")], songs: songs
        ) {
          Picture(.mixFavorites, corner: 26)
        }
      } options: {
      }
      .lit(by: .picture(.mixFavorites))
    }
  }

  private static let title = "Favorites"
}

/// The same, in Library.
struct FavoritesList: View {
  @Environment(Playback.self) private var playback

  var body: some View {
    Favorites { found, gap in
      let songs = found?.songs ?? []
      List {
        Group {
          if found?.isEmpty ?? true { GapView(gap: gap) }
          if !songs.isEmpty { PlayButtons(songs: songs, source: "Favorites").padding(.bottom, 6) }
          ForEach(Array(songs.enumerated()), id: \.element.id) { index, song in
            SongRow(song: song) { playback.play(songs, from: index, source: "Favorites") }
          }
          if let found { ArtistsAndAlbums(found: found) }
        }
        .bareRow()
      }
      .bareList(on: .clear)
    }
  }
}

/// What has a heart. What loses it goes away at once.
private struct Favorites<Shown: View>: View {
  /// With what goes in its place while there is nothing.
  @ViewBuilder let page: (SearchResult?, Gap) -> Shown
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openFavorites(show: $0)
    } page: { (found: SearchResult?, gap) in
      page(
        found.map(marked),
        gap ?? .empty("Songs, albums and artists you mark with a heart appear here."))
    }
  }

  private func marked(_ found: SearchResult) -> SearchResult {
    var left = found
    left.artists.removeAll { !library.starred.contains($0.id) }
    left.albums.removeAll { !library.isStarred($0) }
    left.songs.removeAll { !library.starred.contains($0.id) }
    return left
  }
}

extension SearchResult {
  fileprivate var withoutSongs: SearchResult {
    var others = self
    others.songs = []
    return others
  }
}

extension Album {
  var yearText: String? { year.flatMap { $0 > 0 ? String($0) : nil } }
}

func count(_ number: Int, _ thing: String) -> String {
  "\(written(number)) \(thing)\(number == 1 ? "" : "s")"
}

/// With commas, like the rest of the app, whatever the language of the iPhone.
func written(_ number: Int) -> String {
  number.formatted(.number.locale(Locale(identifier: "en_US")))
}

func hours(_ seconds: Int) -> String {
  let minutes = seconds / 60
  return minutes >= 60 ? "\(minutes / 60) h \(minutes % 60) min" : "\(minutes) min"
}
