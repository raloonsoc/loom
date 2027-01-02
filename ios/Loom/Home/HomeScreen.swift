import LoomCore
import SwiftUI

struct HomeScreen: View {
  @Environment(HomePage.self) private var page
  @Environment(ForYou.self) private var suggestions
  @Environment(Library.self) private var library
  @Environment(Recaps.self) private var recaps
  @Environment(\.scenePhase) private var phase
  /// It does not change halfway through.
  @State private var story: Recap?

  var body: some View {
    let home = page.home
    ScrollView {
      LazyVStack(alignment: .leading, spacing: 0) {
        greeting
        QueueCards()
        if let recap = recaps.current {
          RecapCard(recap: recap) { story = recap }.padding(.horizontal, 20).padding(.bottom, 24)
        }
        if let album = home.featured { FeaturedAlbum(album: album) }
        if !home.recent.isEmpty {
          Heading(title: "Jump back in")
          RecentAlbums(albums: home.recent)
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
          TileRow(title: row.shelf.title, all: row.shelf.all) {
            ForEach(row.albums) { AlbumTile(album: $0) }
          }
        }
        if home.isEmpty { GapView(gap: gap) }
      }
      .padding(.bottom, 20)
    }
    .background { Glow() }
    .navigationTitle("Listen now")
    .navigationBarTitleDisplayMode(.inline)
    .toolbar(removing: .title)
    .toolbar { logo }
    .fullScreenCover(item: $story) { RecapStory(recap: $0) }
    .refreshable {
      async let hearts: Void = library.openStars(again: true)
      await page.refresh()
      await hearts
    }
    .task(id: phase) {
      if phase == .background { return }
      async let mixes: Void = suggestions.open()
      async let hearts: Void = library.openStars()
      async let recap: Void = recaps.open()
      await page.open()
      _ = await (mixes, hearts, recap)
    }
  }

  private var greeting: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(Self.day.string(from: page.now))
        .font(.loom(14, relativeTo: .subheadline, .medium)).foregroundStyle(Color.muted)
      Text(LoomCore.greeting(hour: Calendar.current.component(.hour, from: page.now)))
        .font(.loom(.largeTitle, .bold)).tracking(-0.95).accessibilityAddTraits(.isHeader)
    }
    .padding(.horizontal, 20)
    .padding(.top, 8)
    .padding(.bottom, 16)
  }

  @ViewBuilder private var madeForYou: some View {
    if !suggestions.mixes.isEmpty || !library.starred.isEmpty {
      TileRow(title: "Made for you") {
        if !library.starred.isEmpty {
          Tile(title: "Favorites", note: "Songs with a heart", page: .favorites) {
            Picture(.mixFavorites, corner: 18)
          }
        }
        ForEach(suggestions.mixes) { mix in
          Tile(title: mix.name, note: mix.note, page: .mix(mix)) {
            MixCover(mix: mix, corner: 18)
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
          .foregroundStyle(Color.logo)
        Text("Loom").font(.loom(.headline, .bold))
      }
      .fixedSize()
      .accessibilityElement(children: .ignore)
      .accessibilityLabel("Loom")
    }
    .sharedBackgroundVisibility(.hidden)
  }

  private static let day = {
    let format = DateFormatter()
    format.locale = Locale(identifier: "en_US_POSIX")
    format.dateFormat = "EEEE, MMM d"
    return format
  }()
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

  /// Where the rest of it is.
  fileprivate var all: Page? {
    switch self {
    case .added: .albums(.sorted(.added))
    case .mostPlayed: .albums(.sorted(.mostPlayed))
    case .rediscover: .favorites
    case .random: nil
    }
  }
}
