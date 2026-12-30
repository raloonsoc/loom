import Foundation
import Security

struct VaultError: Error, Equatable {
  let status: OSStatus

  /// Nobody has unlocked the iPhone since it was turned on.
  var isLocked: Bool { status == errSecInteractionNotAllowed }
}

/// One secret in the Keychain, which is encrypted and does not go to other devices with a backup.
actor Vault {
  private let service: String

  init(service: String = Bundle.main.bundleIdentifier ?? "loom") { self.service = service }

  private var item: [CFString: Any] {
    [
      kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: "accounts",
    ]
  }

  func read() throws(VaultError) -> Data? {
    var found: CFTypeRef?
    let query = item.merging([kSecReturnData: true]) { $1 }
    let status = SecItemCopyMatching(query as CFDictionary, &found)
    if status == errSecItemNotFound { return nil }
    try check(status)
    return found as? Data
  }

  func write(_ secret: Data) throws(VaultError) {
    let content: [CFString: Any] = [
      kSecValueData: secret,
      // Music goes on with the screen locked, so it has to be readable then.
      kSecAttrAccessible: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
    ]
    let status = SecItemUpdate(item as CFDictionary, content as CFDictionary)
    guard status == errSecItemNotFound else { return try check(status) }
    try check(SecItemAdd(item.merging(content) { $1 } as CFDictionary, nil))
  }

  func erase() throws(VaultError) {
    let status = SecItemDelete(item as CFDictionary)
    if status != errSecItemNotFound { try check(status) }
  }

  private func check(_ status: OSStatus) throws(VaultError) {
    if status != errSecSuccess { throw VaultError(status: status) }
  }
}
