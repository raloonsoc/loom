import Foundation
import LoomCore
import Security
import Testing

@testable import Loom

extension AppTests {
  @MainActor
  final class AccountsTests {
    private let server: SampleServer
    private let address: ServerAddress
    private let service = "AccountsTests-\(UUID())"
    private let vault: Vault
    private let accounts: Accounts

    init() async throws {
      server = try SampleServer()
      let stream = try await server.start()
      address = try #require(ServerAddress("127.0.0.1:\(stream.port ?? 0)"))
      vault = Vault(service: service)
      accounts = Accounts(vault: vault)
      await accounts.load()
    }

    isolated deinit {
      server.stop()
      SecItemDelete(
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service] as CFDictionary)
    }

    private func restarted() async -> Accounts {
      let accounts = Accounts(vault: vault)
      await accounts.load()
      return accounts
    }

    @Test func theAccountIsStillThereAfterRestarting() async throws {
      #expect(accounts.isLoaded && accounts.current == nil)
      try await accounts.add(address, user: "me", password: "secret")
      let account = try #require(accounts.current)
      #expect(account.host == address.url.absoluteString.dropFirst("http://".count).dropLast())
      let later = await restarted()
      #expect(later.current == account)
      try await #require(later.client(for: account)).ping()
    }

    @Test func aLoginTheServerRejectsIsNotSaved() async throws {
      await #expect(throws: ServerError.self) {
        try await accounts.add(address, user: "me", password: "wrong")
      }
      #expect(accounts.all.isEmpty)
      #expect(try await vault.read() == nil)
    }

    @Test func signingInAgainReplacesTheAccount() async throws {
      try await accounts.add(address, user: "me", password: "secret")
      let first = try #require(accounts.current)
      try await accounts.add(address, user: "other", password: "secret")
      try await accounts.add(address, user: "me", password: "secret")
      #expect(accounts.all.map(\.user) == ["other", "me"])
      #expect(accounts.current?.id == first.id)
    }

    @Test func theChosenAccountIsRemembered() async throws {
      for user in ["one", "two"] {
        try await accounts.add(address, user: user, password: "secret")
      }
      try await accounts.select(accounts.all[0])
      #expect(await restarted().current?.user == "one")
    }

    @Test func signingOutLeavesNothingBehind() async throws {
      for user in ["one", "two"] {
        try await accounts.add(address, user: user, password: "secret")
      }
      try await accounts.remove(accounts.all[1])
      #expect(accounts.current?.user == "one")
      let left = try #require(try await vault.read())
      #expect(!String(decoding: left, as: UTF8.self).contains("two"))
      try await accounts.remove(accounts.all[0])
      #expect(accounts.current == nil)
      #expect(try await vault.read() == nil)
    }

    @Test func thePasswordStaysInThisIPhoneAndCanBeReadWhileLocked() async throws {
      try await accounts.add(address, user: "me", password: "secret")
      var found: CFTypeRef?
      let query: [CFString: Any] = [
        kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecReturnAttributes: true,
      ]
      #expect(SecItemCopyMatching(query as CFDictionary, &found) == errSecSuccess)
      let item = found as? [CFString: Any]
      #expect(
        item?[kSecAttrAccessible] as? String
          == kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly as String)
    }

    @Test func printingAnAccountDoesNotShowIt() async throws {
      try await accounts.add(address, user: "me", password: "secret")
      var said = "\(accounts.all) \(String(reflecting: accounts.current))"
      dump(accounts.all, to: &said)
      #expect(!said.contains("secret"))
    }

    // MARK: - The form

    private func form(_ address: String, password: String = "secret") -> SignInForm {
      let form = SignInForm(accounts: accounts)
      form.address = address
      form.user = " me "
      form.password = password
      return form
    }

    @Test func signsInOverPlainHTTP() async {
      let form = form(" \(address.url.host() ?? ""):\(address.url.port ?? 0)/ ")
      #expect(form.isUnencrypted)
      #expect(await form.connect())
      #expect(form.problem == nil)
      #expect(accounts.current?.user == "me")
    }

    @Test func saysWhatIsWrong() async {
      for (address, password, problem) in [
        (address.url.absoluteString, "wrong", "Wrong username or password"),
        ("ftp://music.example.com", "secret", "That address doesn't look right"),
        ("127.0.0.1:1", "secret", "Can't reach the server"),
      ] {
        let form = form(address, password: password)
        #expect(await !form.connect())
        #expect(form.problem == problem)
        #expect(!form.needsPermission && !form.isBusy)
      }
    }

    @Test func needsEverythingToConnect() {
      #expect(form("music.example.com").isReady)
      #expect(!form(" ").isReady)
      #expect(!form("music.example.com", password: "").isReady)
      #expect(!form("https://music.example.com").isUnencrypted)
    }

    /// Xcode leaves out of the app what it does not know, without a word.
    @Test func mayReachServersAtHome() {
      let info = Bundle.main.infoDictionary
      let security = info?["NSAppTransportSecurity"] as? [String: Any]
      #expect(security?["NSAllowsArbitraryLoads"] as? Bool == true)
      #expect(info?["NSLocalNetworkUsageDescription"] is String)
    }
  }
}
