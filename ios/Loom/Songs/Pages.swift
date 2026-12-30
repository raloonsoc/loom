import LoomCore
import SwiftUI

/// What can be opened from any tab.
enum Page: Hashable {
  case album(Album)
  case mix(Mix)
  case favorites
}

extension View {
  func pages() -> some View {
    navigationDestination(for: Page.self) { page in
      switch page {
      case .album(let album): AlbumPage(album: album)
      case .mix(let mix): MixPage(mix: mix)
      case .favorites: FavoritesPage()
      }
    }
  }
}

struct AlbumPage: View {
  /// As it came in a list, without its songs.
  let album: Album
  @Environment(Library.self) private var library
  @State private var whole: Album?
  @State private var problem: String?
  @State private var attempt = 0

  var body: some View {
    let album = whole ?? album
    SongsPage(
      title: album.name, facts: facts(of: album), songs: album.songs, isAlbum: true, gap: gap
    ) {
      CoverView(id: album.coverArt, size: .large, corner: 16)
    }
    .task(id: attempt) {
      problem = nil
      do {
        try await library.open(album) { whole = $0 }
      } catch {
        if !Task.isCancelled { problem = error.friendly }
      }
    }
  }

  private var gap: Gap {
    if let problem { return .failed(problem) { attempt += 1 } }
    return whole == nil ? .loading : .empty("This album has no songs.")
  }

  private func facts(of album: Album) -> [String] {
    let year = album.year.flatMap { $0 > 0 ? String($0) : nil }
    let singer = [album.artist, year].compactMap(\.self)
    if album.songs.isEmpty { return singer }
    let seconds = album.songs.reduce(0) { $0 + $1.duration }
    return singer + [count(album.songs.count, "song"), hours(seconds)]
  }
}

struct MixPage: View {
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

struct FavoritesPage: View {
  @Environment(Library.self) private var library
  @State private var found: SearchResult?
  @State private var problem: String?
  @State private var attempt = 0

  var body: some View {
    let songs = found?.songs ?? []
    SongsPage(
      title: "Favorites", facts: found == nil ? [] : [count(songs.count, "song")], songs: songs,
      gap: gap
    ) {
      Picture(.mixFavorites, corner: 16)
    }
    .task(id: attempt) {
      problem = nil
      do {
        try await library.openFavorites { found = $0 }
      } catch {
        if !Task.isCancelled { problem = error.friendly }
      }
    }
  }

  private var gap: Gap {
    if let problem, found == nil { return .failed(problem) { attempt += 1 } }
    return found == nil ? .loading : .empty("Songs you mark with a heart appear here.")
  }
}

func count(_ number: Int, _ thing: String) -> String {
  "\(number) \(thing)\(number == 1 ? "" : "s")"
}

func hours(_ seconds: Int) -> String {
  let minutes = seconds / 60
  return minutes >= 60 ? "\(minutes / 60) h \(minutes % 60) min" : "\(minutes) min"
}
