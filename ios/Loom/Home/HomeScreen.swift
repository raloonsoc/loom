import LoomCore
import SwiftUI

struct HomeScreen: View {
  @Environment(HomePage.self) private var page
  @Environment(ForYou.self) private var suggestions
  @Environment(Library.self) private var library
  @Environment(\.scenePhase) private var phase

  var body: some View {
    let home = page.home
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 0) {
        greeting
        if let album = home.featured { FeaturedAlbum(album: album) }
        if !home.recent.isEmpty {
          Heading(title: "Jump back in")
          ForEach(home.recent) { AlbumRow(album: $0, now: page.now) }
        }
        madeForYou
        if !home.onThisDay.isEmpty {
          TileRow(title: "On this day") {
            ForEach(home.onThisDay, id: \.album.id) { found in
              AlbumTile(album: found.album, note: "\(count(found.years, "year")) ago today")
            }
          }
        }
        ForEach(home.shelves, id: \.shelf) { row in
          // The other ones are still to come with the library.
          TileRow(title: row.shelf.title, all: row.shelf == .rediscover ? .favorites : nil) {
            ForEach(row.albums) { AlbumTile(album: $0) }
          }
        }
        if home.isEmpty { GapView(gap: gap) }
      }
      .padding(.bottom, 20)
    }
    .background(Color.page)
    .navigationTitle("Listen now")
    .navigationBarTitleDisplayMode(.inline)
    .toolbar(removing: .title)
    .toolbar { logo }
    .refreshable {
      async let hearts: Void = library.openStars(again: true)
      await page.refresh()
      await hearts
    }
    .task(id: phase) {
      if phase == .background { return }
      async let mixes: Void = suggestions.open()
      async let hearts: Void = library.openStars()
      await page.open()
      _ = await (mixes, hearts)
    }
  }

  private var greeting: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(Self.day.string(from: page.now).uppercased(with: Self.english))
        .font(.caption.weight(.semibold)).foregroundStyle(Color.muted)
      Text(LoomCore.greeting(hour: Calendar.current.component(.hour, from: page.now)))
        .font(.largeTitle.bold()).accessibilityAddTraits(.isHeader)
    }
    .padding(.horizontal, 20)
    .padding(.top, 8)
    .padding(.bottom, 12)
  }

  @ViewBuilder private var madeForYou: some View {
    if !suggestions.mixes.isEmpty || !library.starred.isEmpty {
      TileRow(title: "Made for you") {
        if !library.starred.isEmpty {
          Tile(title: "Favorites", note: "Songs with a heart", page: .favorites) {
            Picture(.mixFavorites, corner: 14)
          }
        }
        ForEach(suggestions.mixes) { mix in
          Tile(title: mix.name, note: mix.note, page: .mix(mix)) {
            MixCover(mix: mix, corner: 14)
          }
        }
      }
    }
  }

  private var gap: Gap {
    if page.isLoading { return .loading }
    if let error = page.error {
      return .failed(error.friendly) { Task { await page.refresh() } }
    }
    return .empty("Your library is empty. Add music to your server and it will appear here.")
  }

  private var logo: some ToolbarContent {
    ToolbarItem(placement: .topBarLeading) {
      HStack(spacing: 8) {
        Image(.logo).resizable().scaledToFit().frame(height: 26)
          .foregroundStyle(Color.accentColor)
        Text("Loom").font(.headline)
      }
      .fixedSize()
      .accessibilityElement(children: .ignore)
      .accessibilityLabel("Loom")
    }
    .sharedBackgroundVisibility(.hidden)
  }

  private static let english = Locale(identifier: "en_US_POSIX")
  private static let day = {
    let format = DateFormatter()
    format.locale = english
    format.dateFormat = "EEEE · MMM d"
    return format
  }()
}

private struct AlbumRow: View {
  let album: Album
  let now: Date

  var body: some View {
    NavigationLink(value: Page.album(album)) {
      HStack(spacing: 12) {
        CoverView(id: album.coverArt, corner: 6).frame(width: 44, height: 44)
        VStack(alignment: .leading, spacing: 1) {
          Text(album.name).font(.body.weight(.medium))
          Text(album.artist ?? "").font(.subheadline).foregroundStyle(Color.muted)
        }
        .lineLimit(1)
        Spacer(minLength: 0)
        if let played = album.playedAt {
          Text(ago(played, now: now, timeZone: .current)).font(.caption.weight(.semibold))
            .foregroundStyle(Color.muted).lineLimit(1).fixedSize()
        }
      }
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .padding(.horizontal, 20)
    .padding(.vertical, 6)
  }
}

extension Shelf {
  fileprivate var title: String {
    switch self {
    case .added: "Recently added"
    case .mostPlayed: "Most played"
    case .rediscover: "Rediscover"
    case .random: "Random picks"
    }
  }
}
