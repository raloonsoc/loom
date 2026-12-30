import SwiftUI

@main
struct LoomApp: App {
  @State private var accounts = Accounts()
  @State private var playback: Playback
  @State private var covers: Covers
  private let nowPlaying: NowPlaying

  init() {
    let playback = Playback()
    let covers = Covers()
    _playback = State(initialValue: playback)
    _covers = State(initialValue: covers)
    nowPlaying = NowPlaying(playback, covers)
  }

  var body: some Scene {
    WindowGroup {
      RootView(accounts: accounts)
        .environment(playback)
        .environment(covers)
    }
  }
}
