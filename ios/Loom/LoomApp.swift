import SwiftUI

@main
struct LoomApp: App {
  @State private var accounts = Accounts()
  @State private var settings: Settings
  @State private var playback: Playback
  @State private var covers: Covers
  @State private var transfers: Transfers
  private let nowPlaying: NowPlaying

  init() {
    UIFont.useLoomInBars()
    let settings = Settings()
    let playback = Playback(settings)
    let covers = Covers()
    _settings = State(initialValue: settings)
    _playback = State(initialValue: playback)
    _covers = State(initialValue: covers)
    _transfers = State(initialValue: Transfers())
    nowPlaying = NowPlaying(playback, covers)
  }

  var body: some Scene {
    WindowGroup {
      RootView(accounts: accounts, transfers: transfers)
        .font(.loom(.body))
        .coverAccent()
        .environment(playback)
        .environment(covers)
        .environment(settings)
        .preferredColorScheme(settings.appearance.scheme)
    }
    .backgroundTask(.urlSession(URLSessionConfiguration.downloadsName)) { await transfers.finish() }
  }
}
