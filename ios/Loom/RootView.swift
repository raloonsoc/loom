import SwiftUI

struct RootView: View {
  let accounts: Accounts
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
  }
}
