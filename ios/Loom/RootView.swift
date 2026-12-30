import SwiftUI

struct RootView: View {
  /// What is shown of the account in use.
  private struct Shown {
    let library: Library
    let home: HomePage
    let suggestions: ForYou
    let playlists: Playlists
    let actions: Actions
    let downloads: Downloads
  }

  let accounts: Accounts
  let transfers: Transfers
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @Environment(\.scenePhase) private var phase
  @State private var shown: Shown?
  @State private var files: [UUID: AccountFiles] = [:]

  var body: some View {
    Group {
      if accounts.current != nil, let shown {
        MainView()
          .environment(accounts)
          .environment(shown.library)
          .environment(shown.playlists)
          .environment(shown.actions)
          .environment(shown.downloads)
          .environment(shown.home)
          .environment(shown.suggestions)
          // Another account starts again from the first page.
          .id(ObjectIdentifier(shown.library))
      } else if accounts.isLoaded, accounts.current == nil {
        SignInView(accounts: accounts, isFirst: true)
      } else {
        Color.page.ignoresSafeArea()
      }
    }
    .task(id: phase) {
      await accounts.load()
      if phase == .active, let shown {
        await shown.downloads.open()
        await shown.downloads.catchUp(shown.playlists)
      }
    }
    .onChange(of: accounts.current) { old, new in
      if old != new { use(new) }
    }
    .onChange(of: accounts.all) { old, new in
      for account in old where !new.contains(where: { $0.id == account.id }) { forget(account) }
    }
  }

  private func use(_ account: Account?) {
    let client = account.flatMap(accounts.client)
    let files = account.map(files(of:))
    covers.use(client, account: account?.id)
    shown?.downloads.close()
    shown = nil
    if let account, let client, let files {
      let library = Library(client, files)
      let playlists = Playlists(client, files)
      let downloads = Downloads(
        client, files, transfers, Extras(library, covers), account: account.id)
      playlists.onRead = { list in Task { await downloads.update(list) } }
      playback.use(client, savedIn: SavedQueue(files)) { [weak downloads] in
        downloads?.file(of: $0)
      }
      Task {
        await downloads.open()
        await downloads.catchUp(playlists)
      }
      shown = Shown(
        library: library, home: HomePage(library, account: account.id),
        suggestions: ForYou(library), playlists: playlists,
        actions: Actions(playback, library, playlists, downloads), downloads: downloads)
    } else {
      playback.use(nil, savedIn: nil)
    }
  }

  private func files(of account: Account) -> AccountFiles {
    if let known = files[account.id] { return known }
    let new = AccountFiles(account.id)
    files[account.id] = new
    return new
  }

  private func forget(_ account: Account) {
    covers.forget(account.id)
    Task { await transfers.cancel(account.id) }
    let old = files(of: account)
    files[account.id] = nil
    Task { await old.erase() }
  }
}
