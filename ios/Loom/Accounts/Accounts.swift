import Foundation
import LoomCore
import OSLog

/// The servers someone has signed in to, and the one in use.
@Observable
final class Accounts {
  private(set) var all: [Account] = []
  private(set) var current: Account?
  /// Until then, nobody knows if there is an account.
  private(set) var isLoaded = false

  @ObservationIgnored private var clients: [Account.ID: SubsonicClient] = [:]
  @ObservationIgnored private let vault: Vault

  private struct Saved: Codable {
    var all: [Account]
    var current: Account.ID?
  }

  init(vault: Vault = Vault()) { self.vault = vault }

  func load() async {
    if isLoaded { return }
    do {
      let saved = try await vault.read().map { try JSONDecoder().decode(Saved.self, from: $0) }
      if isLoaded { return }
      all = saved?.all ?? []
      current = all.first { $0.id == saved?.current } ?? all.first
    } catch let error as VaultError where error.isLocked {
      // iOS may start the app before the first unlock. It is asked again once it is on screen.
      return
    } catch {
      Self.log.error("The accounts cannot be read: \(error)")
    }
    isLoaded = true
  }

  /// Checks the login with the server before saving it.
  func add(_ server: ServerAddress, user: String, password: String) async throws {
    try await SubsonicClient(server: server, user: user, password: password).ping()
    let address = server.url.absoluteString
    let old = all.first { $0.address == address && $0.user == user }
    let account = Account(
      id: old?.id ?? UUID(), address: address, user: user, password: password)
    try await save(all.filter { $0.id != account.id } + [account], current: account)
    clients[account.id] = nil
  }

  func select(_ account: Account) async throws { try await save(all, current: account) }

  func remove(_ account: Account) async throws {
    let rest = all.filter { $0.id != account.id }
    try await save(rest, current: current?.id == account.id ? rest.first : current)
    clients[account.id] = nil
  }

  func client(for account: Account) -> SubsonicClient? {
    if let client = clients[account.id] { return client }
    guard let server = account.server else { return nil }
    let client = SubsonicClient(server: server, user: account.user, password: account.password)
    clients[account.id] = client
    return client
  }

  /// Nothing changes on screen unless it will still be there the next time.
  private func save(_ accounts: [Account], current: Account?) async throws {
    if accounts.isEmpty {
      try await vault.erase()
    } else {
      let saved = Saved(all: accounts, current: current?.id)
      try await vault.write(try JSONEncoder().encode(saved))
    }
    all = accounts
    self.current = current
  }

  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "Accounts")
}
