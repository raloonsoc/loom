import SwiftUI

@main
struct LoomApp: App {
  @State private var accounts = Accounts()

  var body: some Scene {
    WindowGroup {
      RootView(accounts: accounts)
    }
  }
}
