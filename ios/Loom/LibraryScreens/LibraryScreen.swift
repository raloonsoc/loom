import LoomCore
import SwiftUI

struct LibraryScreen: View {
  @Environment(Library.self) private var library
  @Environment(Actions.self) private var actions
  /// Of the albums.
  @State private var order = AlbumList.name

  var body: some View {
    let offered = LibrarySection.offered(library.sections)
    // The server may not offer the one that was open.
    let section = offered.contains(actions.section) ? actions.section : .albums
    // Inside something that stays, so that the bar does too.
    ZStack { shown(section) }
      .safeAreaBar(edge: .top) {
        SectionBar(all: offered, chosen: section) { actions.section = $0 }
      }
      .background { Glow() }
      .navigationTitle("Library")
      .toolbarTitleDisplayMode(.inlineLarge)
      .toolbar { if section == .albums { AlbumLayoutPicker() } }
      .task { await library.openSections() }
  }

  @ViewBuilder private func shown(_ section: LibrarySection) -> some View {
    switch section {
    case .albums: AlbumFeedGrid(source: .sorted(order), order: $order, isWhole: true)
    case .artists: ArtistsList()
    case .genres: GenreTiles()
    case .years: DecadeTiles()
    case .favorites: FavoritesList()
    case .folders: FolderList(folder: nil)
    case .radio: StationList()
    case .podcasts: ShowList()
    case .downloads: DownloadedLists()
    }
  }
}

private struct SectionBar: View {
  let all: [LibrarySection]
  let chosen: LibrarySection
  let choose: (LibrarySection) -> Void
  @Namespace private var row

  var body: some View {
    ScrollViewReader { place in
      ScrollView(.horizontal) {
        HStack(spacing: 0) {
          ForEach(all, id: \.self) { button($0).id($0) }
        }
        .padding(4)
        .glassEffect(.regular, in: .capsule)
      }
      .contentMargins(.horizontal, 20, for: .scrollContent)
      .scrollIndicators(.hidden)
      .scrollClipDisabled()
      .onChange(of: chosen) { withAnimation { place.scrollTo(chosen, anchor: .center) } }
    }
    .padding(.vertical, 6)
  }

  private func button(_ section: LibrarySection) -> some View {
    Button {
      withAnimation(.snappy(duration: 0.25)) { choose(section) }
    } label: {
      Label(section.name, icon: section.icon, 19)
        .labelStyle(.titleAndIcon)
        .font(.loom(.subheadline, .semibold))
        .padding(.leading, 13)
        .padding(.trailing, 16)
        .frame(minHeight: 44)
        .background {
          if section == chosen {
            Capsule().fill(Color.primary.opacity(0.14)).matchedGeometryEffect(id: "pill", in: row)
          }
        }
        .contentShape(.capsule)
    }
    .buttonStyle(.plain)
    .accessibilityAddTraits(section == chosen ? .isSelected : [])
  }
}

extension LibrarySection {
  fileprivate var name: LocalizedStringKey {
    switch self {
    case .albums: "Albums"
    case .artists: "Artists"
    case .genres: "Genres"
    case .years: "Years"
    case .favorites: "Favorites"
    case .folders: "Folders"
    case .radio: "Radio"
    case .podcasts: "Podcasts"
    case .downloads: "Downloads"
    }
  }

  fileprivate var icon: ImageResource {
    switch self {
    case .albums: .disc3
    case .artists: .user02
    case .genres: .musicNote01
    case .years: .clock01
    case .favorites: .favourite
    case .folders: .folder01
    case .radio: .radio01
    case .podcasts: .mic01
    case .downloads: .download
    }
  }
}
