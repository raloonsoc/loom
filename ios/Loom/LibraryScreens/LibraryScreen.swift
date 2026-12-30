import LoomCore
import SwiftUI

struct LibraryScreen: View {
  @Environment(Library.self) private var library

  var body: some View {
    List {
      ForEach(LibrarySection.offered(library.sections), id: \.self) { section in
        let look = section.look
        row(look.name, look.icon, look.page)
      }
      row("Downloads", "arrow.down.circle", .downloads)
    }
    .bareList()
    .navigationTitle("Library")
    .task { await library.openSections() }
  }

  private func row(_ name: String, _ icon: String, _ page: Page) -> some View {
    NavigationLink(value: page) {
      Label {
        Text(name).font(.body.weight(.medium))
      } icon: {
        Image(systemName: icon).foregroundStyle(Color.accentColor)
      }
      .padding(.vertical, 6)
    }
    .listRowBackground(Color.clear)
    .listRowSeparatorTint(Color.border)
  }
}

extension LibrarySection {
  fileprivate var look: (name: String, icon: String, page: Page) {
    switch self {
    case .albums: ("Albums", "square.stack", .albums(.sorted(.name)))
    case .artists: ("Artists", "music.microphone", .artists)
    case .genres: ("Genres", "guitars", .genres)
    case .years: ("Years", "calendar", .years)
    case .favorites: ("Favorites", "heart", .favorites)
    case .folders: ("Folders", "folder", .folder(nil))
    case .radio: ("Radio", "antenna.radiowaves.left.and.right", .radio)
    case .podcasts: ("Podcasts", "microphone", .podcasts)
    }
  }
}
