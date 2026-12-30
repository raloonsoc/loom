import SwiftUI

struct RootView: View {
  let accounts: Accounts
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @Environment(\.scenePhase) private var phase

  var body: some View {
    Group {
      if let account = accounts.current {
        // Another account starts again from the first page.
        MainView(accounts: accounts).id(account.id)
      } else if accounts.isLoaded {
        SignInView(accounts: accounts, isFirst: true)
      } else {
        Color.page.ignoresSafeArea()
      }
    }
    .task(id: phase) { await accounts.load() }
    .onChange(of: accounts.current) { old, new in
      if old != new { use(new, insteadOf: old) }
    }
    .onChange(of: accounts.all) { old, new in
      for account in old where !new.contains(where: { $0.id == account.id }) { forget(account) }
    }
  }

  private func use(_ account: Account?, insteadOf old: Account?) {
    let client = account.flatMap(accounts.client)
    covers.use(client, account: account?.id)
    playback.use(
      client, savedIn: account.map { SavedQueue($0.id) },
      erasingTheOld: old.map { old in !accounts.all.contains { $0.id == old.id } } ?? false)
  }

  private func forget(_ account: Account) {
    covers.forget(account.id)
    Task { await SavedQueue(account.id).erase() }
  }
}
