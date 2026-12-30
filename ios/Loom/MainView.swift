import SwiftUI

enum AppTab { case home, library, playlists, search }

/// What there is once signed in.
struct MainView: View {
  let accounts: Accounts
  @Environment(Playback.self) private var playback
  @Environment(Library.self) private var library
  @State private var tab = AppTab.home
  @State private var isPlayerOpen = false
  @Namespace private var player

  var body: some View {
    TabView(selection: $tab) {
      Tab("Listen now", systemImage: "house", value: .home) {
        NavigationStack {
          HomeScreen()
            .toolbar {
              NavigationLink {
                SettingsView(accounts: accounts)
              } label: {
                Label("Settings", systemImage: "gearshape")
              }
            }
            .pages()
        }
      }
      Tab("Library", systemImage: "square.stack", value: .library) {
        NavigationStack { LibraryScreen().pages() }
      }
      Tab("Playlists", systemImage: "music.note.list", value: .playlists) {
        NavigationStack { page("Playlists") }
      }
      Tab(value: .search, role: .search) {
        NavigationStack { SearchScreen(library).pages() }
      }
    }
    .tabBarMinimizeBehavior(.onScrollDown)
    .miniPlayer(isShown: playback.current != nil) {
      MiniPlayer(isCovered: isPlayerOpen) { isPlayerOpen = true }
        .matchedTransitionSource(id: "player", in: player)
    }
    .fullScreenCover(isPresented: $isPlayerOpen) {
      PlayerView().navigationTransition(.zoom(sourceID: "player", in: player))
    }
    .alert(playback.problem ?? "", isPresented: hasProblem) {}
  }

  private var hasProblem: Binding<Bool> {
    Binding(get: { playback.problem != nil }, set: { if !$0 { playback.problem = nil } })
  }

  private func page(_ title: LocalizedStringKey) -> some View {
    ContentUnavailableView {
      Label("Not ready yet", systemImage: "hammer")
    } description: {
      Text("This page comes in a later version of Loom.")
    }
    .background(Color.page)
    .navigationTitle(title)
  }
}
