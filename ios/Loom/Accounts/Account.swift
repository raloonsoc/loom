import Foundation
import LoomCore

/// Someone's login in a server. Printing it never shows the password.
struct Account: Hashable, Codable, Identifiable {
  let id: UUID
  let address: String
  let user: String
  let password: String

  var server: ServerAddress? { ServerAddress(address) }

  /// The address as people say it.
  var host: String {
    let start = address.range(of: "://")?.upperBound ?? address.startIndex
    return address[start...].trimmingCharacters(in: CharacterSet(charactersIn: "/"))
  }
}

extension Account: CustomStringConvertible, CustomReflectable {
  var description: String { "Account([REDACTED])" }
  var customMirror: Mirror { Mirror(self, children: []) }
}
