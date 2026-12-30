import LoomCore
import SwiftUI

struct LibraryScreen: View {
  @Environment(Library.self) private var library
  @Environment(\.accent) private var accent

  var body: some View {
    List {
      ForEach(LibrarySection.offered(library.sections), id: \.self) { section in
        let look = section.look
        row(look.name, look.icon, look.page)
      }
      row("Downloads", .download, .downloads)
    }
    .bareList()
    .navigationTitle("Library")
    .task { await library.openSections() }
  }

  private func row(_ name: String, _ icon: ImageResource, _ page: Page) -> some View {
    NavigationLink(value: page) {
      Label {
        Text(name).font(.loom(.body, .medium))
      } icon: {
        Icon(icon).foregroundStyle(accent.color)
      }
      .padding(.vertical, 6)
    }
    .listRowBackground(Color.clear)
    .listRowSeparatorTint(Color.border)
  }
}

extension LibrarySection {
  fileprivate var look: (name: String, icon: ImageResource, page: Page) {
    switch self {
    case .albums: ("Albums", .disc3, .albums(.sorted(.name)))
    case .artists: ("Artists", .user02, .artists)
    case .genres: ("Genres", .musicNote01, .genres)
    case .years: ("Years", .clock01, .years)
    case .favorites: ("Favorites", .favourite, .favorites)
    case .folders: ("Folders", .folder01, .folder(nil))
    case .radio: ("Radio", .radio01, .radio)
    case .podcasts: ("Podcasts", .mic01, .podcasts)
    }
  }
}
