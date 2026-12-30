import LoomCore
import SwiftUI

struct AlbumScreen: View {
  /// As it came in a list, without its songs.
  let album: Album
  @Environment(Library.self) private var library
  @Environment(Actions.self) private var actions

  var body: some View {
    Loader {
      try await library.open(album, show: $0)
    } page: { whole, gap in
      let album = whole ?? album
      SongsPage(
        title: album.name, facts: facts(of: album), songs: album.songs, isAlbum: true,
        download: DownloadButton(key: .init(kind: .album, id: album.id)) {
          actions.download(album)
        },
        gap: gap ?? .empty("This album has no songs.")
      ) {
        CoverView(id: album.coverArt, size: .large, corner: 16, icon: .disc3)
      } options: {
        StarButton(isOn: library.isStarred(album)) { actions.toggleStar(album) }
        Menu("Album options", image: .moreHorizontal) { AlbumMenu(album: album) }
      }
    }
  }

  private func facts(of album: Album) -> [String] {
    let singer = [album.artist, album.yearText].compactMap(\.self)
    if album.songs.isEmpty { return singer }
    let seconds = album.songs.reduce(0) { $0 + $1.duration }
    return singer + [count(album.songs.count, "song"), hours(seconds)]
  }
}

struct MixScreen: View {
  let mix: Mix
  @Environment(ForYou.self) private var suggestions
  @Environment(Actions.self) private var actions

  var body: some View {
    let songs = mix.songs.filter { song in !suggestions.hidden.contains { $0.id == song.id } }
    SongsPage(
      title: mix.name, facts: [mix.note, count(songs.count, "song")], songs: songs,
      gap: .empty("Nothing here for now.")
    ) {
      MixCover(mix: mix, size: .large, corner: 16)
    } options: {
      if !songs.isEmpty {
        Button("Save as playlist", image: .playListAdd) {
          actions.naming = .new(songs, named: "\(mix.name) · \(Self.day.string(from: .now))")
        }
      }
    }
  }

  private static let day = {
    let format = DateFormatter()
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "d MMM"
    return format
  }()
}

struct FavoritesScreen: View {
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openFavorites(show: $0)
    } page: { (found: SearchResult?, gap) in
      // What loses its heart goes away at once.
      let songs = found?.songs.filter { library.starred.contains($0.id) } ?? []
      SongsPage(
        title: "Favorites", facts: found == nil ? [] : [count(songs.count, "song")], songs: songs,
        others: others(found),
        gap: gap ?? .empty("Songs, albums and artists you mark with a heart appear here.")
      ) {
        Picture(.mixFavorites, corner: 16)
      } options: {
      }
    }
  }

  private func others(_ found: SearchResult?) -> SearchResult? {
    var others = found
    others?.songs = []
    others?.artists.removeAll { !library.starred.contains($0.id) }
    others?.albums.removeAll { !library.isStarred($0) }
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
