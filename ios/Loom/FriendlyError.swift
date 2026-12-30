import Foundation
import LoomCore

extension Error {
  /// What went wrong, for people.
  var friendly: String {
    switch self {
    case let error as ServerError where error.isBadLogin: "Wrong username or password"
    case let error as ServerError: error.message
    case is VaultError: "The account couldn't be saved on this iPhone"
    case URLError.notConnectedToInternet: "You're offline"
    case URLError.secureConnectionFailed, URLError.serverCertificateUntrusted,
      URLError.serverCertificateHasUnknownRoot, URLError.serverCertificateHasBadDate,
      URLError.serverCertificateNotYetValid:
      "Can't make a secure connection to the server"
    default: "Can't reach the server"
    }
  }
}
