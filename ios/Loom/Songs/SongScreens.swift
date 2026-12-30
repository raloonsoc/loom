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
      let album = whole ?? album
      SongsPage(
        title: album.name, facts: facts(of: album), songs: album.songs, isAlbum: true,
        gap: gap ?? .empty("This album has no songs.")
      ) {
        CoverView(id: album.coverArt, size: .large, corner: 16)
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

  var body: some View {
    SongsPage(
      title: mix.name, facts: [mix.note, count(mix.songs.count, "song")], songs: mix.songs,
      gap: .empty("Nothing here for now.")
    ) {
      MixCover(mix: mix, size: .large, corner: 16)
    }
  }
}

struct FavoritesScreen: View {
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openFavorites(show: $0)
    } page: { (found: SearchResult?, gap) in
      let songs = found?.songs ?? []
      SongsPage(
        title: "Favorites", facts: found == nil ? [] : [count(songs.count, "song")], songs: songs,
        gap: gap ?? .empty("Songs you mark with a heart appear here.")
      ) {
        Picture(.mixFavorites, corner: 16)
      }
    }
  }
}

extension Album {
  var yearText: String? { year.flatMap { $0 > 0 ? String($0) : nil } }
}

func count(_ number: Int, _ thing: String) -> String {
  "\(number) \(thing)\(number == 1 ? "" : "s")"
}

private func hours(_ seconds: Int) -> String {
  let minutes = seconds / 60
  return minutes >= 60 ? "\(minutes / 60) h \(minutes % 60) min" : "\(minutes) min"
}
