import LoomCore
import SwiftUI

/// What can be opened from any tab.
enum Page: Hashable {
  case album(Album)
  case mix(Mix)
  case favorites
  case playlist(Playlist)
  case albums(AlbumSource)
  case artists
  case artist(Artist)
  case genres
  case years
  /// Nil for the folders everything else is in.
  case folder(Folder?)
  case radio
  case podcasts
  case show(Show)
  case downloads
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
      case .artists: ArtistsScreen()
      case .artist(let artist): ArtistScreen(artist: artist)
      case .genres: GenresScreen()
      case .years: YearsScreen()
      case .folder(let folder): FolderScreen(folder: folder)
      case .radio: RadioScreen()
      case .podcasts: PodcastsScreen()
      case .show(let show): ShowScreen(show: show)
      case .downloads: DownloadsScreen()
      case .downloadedSongs: DownloadedSongsScreen()
      case .settings: SettingsView()
      case .statistics: StatisticsScreen()
      case .notInterested: NotInterestedScreen()
      }
    }
  }
}
