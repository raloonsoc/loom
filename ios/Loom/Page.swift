import LoomCore
import SwiftUI

/// What can be opened from any tab.
enum Page: Hashable {
  case album(Album)
  case mix(Mix)
  case favorites
  case playlist(Playlist)
  case albums(AlbumSource)
  case artist(Artist)
  case topSongs(Artist, [Song])
  case releases(String, [Album])
  case folder(Folder)
  case show(Show)
  case downloadedSongs
  case settings
  case statistics
  case notInterested
}

extension View {
  func pages() -> some View {
    navigationDestination(for: Page.self) { page in
      switch page {
      case .album(let album): AlbumScreen(album: album)
      case .mix(let mix): MixScreen(mix: mix)
      case .favorites: FavoritesScreen()
      case .playlist(let list): PlaylistScreen(playlist: list)
      case .albums(let source): AlbumsScreen(source: source)
      case .artist(let artist): ArtistScreen(artist: artist)
      case .topSongs(let artist, let songs): TopSongsScreen(artist: artist, songs: songs)
      case .releases(let title, let albums): ReleasesScreen(title: title, albums: albums)
      case .folder(let folder): FolderScreen(folder: folder)
      case .show(let show): ShowScreen(show: show)
      case .downloadedSongs: DownloadedSongsScreen()
      case .settings: SettingsView()
      case .statistics: StatisticsScreen()
      case .notInterested: NotInterestedScreen()
      }
    }
  }
}
