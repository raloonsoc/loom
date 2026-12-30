import Foundation
import OSLog

/// What is kept on the phone for an account. There must be only one for each, so that nothing is
/// written after erasing it.
actor AccountFiles {
  nonisolated let folder: URL
  /// Inside the same folder, so it goes away with the rest.
  nonisolated let plays: PlayStore
  private var isErased = false

  init(_ account: UUID, in root: URL = .applicationSupportDirectory) {
    folder = Self.folder(of: account, in: root)
    plays = PlayStore(folder.appending(component: "plays.sqlite"))
  }

  static func folder(of account: UUID, in root: URL) -> URL {
    root.appending(components: "Accounts", account.uuidString)
  }

  /// In seconds. Nil if there is nothing.
  func age(of name: String) -> TimeInterval? {
    let path = file(name).path(percentEncoded: false)
    let facts = try? FileManager.default.attributesOfItem(atPath: path)
    return (facts?[.modificationDate] as? Date).map { -$0.timeIntervalSinceNow }
  }

  func read<Content: Decodable & Sendable>(_ name: String) -> Content? {
    guard let data = try? Data(contentsOf: file(name)) else { return nil }
    return try? JSONDecoder().decode(Content.self, from: data)
  }

  func write(_ content: some Encodable & Sendable, to name: String) {
    if isErased { return }
    do {
      try Self.make(folder)
      try JSONEncoder().encode(content).write(to: file(name), options: .atomic)
    } catch {
      Self.log.error("A file of the account cannot be saved: \(error)")
    }
  }

  func erase(_ name: String) { try? FileManager.default.removeItem(at: file(name)) }

  func erase() async {
    isErased = true
    await plays.close()
    try? FileManager.default.removeItem(at: folder)
  }

  static func make(_ folder: URL) throws {
    if FileManager.default.fileExists(atPath: folder.path(percentEncoded: false)) { return }
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    // Most of it comes from the server, and the accounts do not go to another phone either.
    var values = URLResourceValues()
    values.isExcludedFromBackup = true
    var folder = folder
    try folder.setResourceValues(values)
  }

  /// Names have ids of the server, with any letters.
  private func file(_ name: String) -> URL {
    let safe = name.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? name
    return folder.appending(component: "\(safe).json")
  }

  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "AccountFiles")
}
