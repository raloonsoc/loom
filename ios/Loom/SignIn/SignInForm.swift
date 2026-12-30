import LoomCore
import SwiftUI

@Observable
final class SignInForm {
  var address = ""
  var user = ""
  var password = ""
  private(set) var problem: String?
  /// iOS does not let the app reach the local network, or has just asked about it.
  private(set) var needsPermission = false
  private(set) var isBusy = false

  @ObservationIgnored private let accounts: Accounts

  init(accounts: Accounts) { self.accounts = accounts }

  var isReady: Bool {
    !isBusy && !address.trimmingCharacters(in: .whitespaces).isEmpty
      && !user.trimmingCharacters(in: .whitespaces).isEmpty && !password.isEmpty
  }

  var isUnencrypted: Bool { ServerAddress(address)?.url.scheme == "http" }

  /// True once signed in.
  func connect() async -> Bool {
    guard isReady else { return false }
    problem = nil
    needsPermission = false
    guard let server = ServerAddress(address) else {
      problem = "That address doesn't look right"
      return false
    }
    isBusy = true
    defer { isBusy = false }
    do {
      try await accounts.add(
        server, user: user.trimmingCharacters(in: .whitespaces), password: password)
      return true
    } catch is CancellationError {
      return false
    } catch {
      needsPermission =
        error is URLError ? await LocalNetwork.isDenied(for: server.url) : false
      problem =
        needsPermission
        ? "Loom needs your permission to reach servers on your local network." : error.friendly
      return false
    }
  }

  /// Someone may have just answered the question about the local network, here or in Settings.
  func cameBack() async -> Bool { needsPermission ? await connect() : false }
}
