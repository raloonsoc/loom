import LoomCore
import SwiftUI

struct LibraryScreen: View {
  @Environment(Library.self) private var library

  var body: some View {
    List(LibrarySection.offered(library.sections), id: \.self) { section in
      if let look = section.look {
        NavigationLink(value: look.page) {
          Label {
            Text(look.name).font(.body.weight(.medium))
          } icon: {
            Image(systemName: look.icon).foregroundStyle(Color.accentColor)
          }
          .padding(.vertical, 6)
        }
        .listRowBackground(Color.clear)
        .listRowSeparatorTint(Color.border)
      }
    }
    .bareList()
    .navigationTitle("Library")
    .task { await library.openSections() }
  }
}

extension LibrarySection {
  /// Nil for those without a page yet.
  fileprivate var look: (name: String, icon: String, page: Page)? {
    switch self {
    case .albums: ("Albums", "square.stack", .albums(.sorted(.name)))
    case .artists: ("Artists", "music.microphone", .artists)
    case .genres: ("Genres", "guitars", .genres)
    case .years: ("Years", "calendar", .years)
    case .favorites: ("Favorites", "heart", .favorites)
    case .folders: ("Folders", "folder", .folder(nil))
    case .radio, .podcasts: nil
    }
  }
}
