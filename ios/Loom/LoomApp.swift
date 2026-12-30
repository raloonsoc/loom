import SwiftUI

@main
struct LoomApp: App {
  @State private var accounts = Accounts()
  @State private var playback: Playback
  @State private var covers: Covers
  @State private var transfers: Transfers
  private let nowPlaying: NowPlaying

  init() {
    let playback = Playback()
    let covers = Covers()
    _playback = State(initialValue: playback)
    _covers = State(initialValue: covers)
    _transfers = State(initialValue: Transfers())
    nowPlaying = NowPlaying(playback, covers)
  }

  var body: some Scene {
    WindowGroup {
      RootView(accounts: accounts, transfers: transfers)
        .environment(playback)
        .environment(covers)
    }
    .backgroundTask(.urlSession(URLSessionConfiguration.downloadsName)) { await transfers.finish() }
  }
}
