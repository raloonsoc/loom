import SwiftUI

enum AppTab { case home, library, playlists, search }

/// What there is once signed in.
struct MainView: View {
  let accounts: Accounts
  @State private var tab = AppTab.home

  var body: some View {
    TabView(selection: $tab) {
      Tab("Listen now", systemImage: "house", value: .home) {
        NavigationStack {
          page("Listen now").toolbar {
            NavigationLink {
              SettingsView(accounts: accounts)
            } label: {
              Label("Settings", systemImage: "gearshape")
            }
          }
        }
      }
      Tab("Library", systemImage: "square.stack", value: .library) {
        NavigationStack { page("Library") }
      }
      Tab("Playlists", systemImage: "music.note.list", value: .playlists) {
        NavigationStack { page("Playlists") }
      }
      Tab(value: .search, role: .search) {
        NavigationStack { page("Search") }
      }
    }
  }

  private func page(_ title: LocalizedStringKey) -> some View {
    ContentUnavailableView(
      "Not ready yet", systemImage: "hammer",
      description: Text("This page comes in a later version of Loom.")
    )
    .background(Color.page)
    .navigationTitle(title)
  }
}
