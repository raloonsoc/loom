import SwiftUI

enum AppTab { case home, library, playlists, search }

/// What there is once signed in.
struct MainView: View {
  @Environment(Playback.self) private var playback
  @Environment(Library.self) private var library
  @Environment(Playlists.self) private var playlists
  @Environment(Actions.self) private var actions
  @Namespace private var player

  var body: some View {
    @Bindable var actions = actions
    TabView(selection: $actions.tab) {
      Tab(value: .home) {
        stack(.home) {
          HomeScreen().toolbar {
            NavigationLink(value: Page.settings) { Label("Settings", image: .settings02) }
              .tint(.primary)
          }
        }
      } label: {
        Label("Listen now", image: .home01)
      }
      Tab(value: .library) {
        stack(.library) { LibraryScreen() }
      } label: {
        Label("Library", image: .disc3)
      }
      Tab(value: .playlists) {
        stack(.playlists) { PlaylistsScreen() }
      } label: {
        Label("Playlists", image: .playlist01)
      }
      Tab(value: .search, role: .search) {
        stack(.search) { SearchScreen(library) }
      } label: {
        Label("Search", image: .search01)
      }
    }
    .tabBarMinimizeBehavior(.onScrollDown)
    // The field of the search is in the bar of the tabs.
    .tabViewSearchActivation(.searchTabSelection)
    .miniPlayer(isShown: playback.current != nil) {
      MiniPlayer(isCovered: actions.isPlayerOpen) { actions.isPlayerOpen = true }
        .matchedTransitionSource(id: "player", in: player)
    }
    .questions(isOnTop: !actions.isPlayerOpen)
    .fullScreenCover(isPresented: $actions.isPlayerOpen) {
      PlayerView().navigationTransition(.zoom(sourceID: "player", in: player))
    }
    .alert(playback.problem ?? "", isPresented: hasProblem) {}
    // Every page shows hearts, and every menu can add to a playlist.
    .task { await library.openStars() }
    .task { await playlists.open() }
  }

  private var hasProblem: Binding<Bool> {
    Binding(get: { playback.problem != nil }, set: { if !$0 { playback.problem = nil } })
  }

  private func stack(_ tab: AppTab, @ViewBuilder first: () -> some View) -> some View {
    let path = Binding(
      get: { actions.paths[tab] ?? [] }, set: { actions.paths[tab] = $0 })
    return NavigationStack(path: path) { first().pages() }.messages()
  }
}
