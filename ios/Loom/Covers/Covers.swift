import CryptoKit
import LoomCore
import UIKit

/// The covers of the account in use. They are kept where iOS can delete them if it needs the space.
@Observable
final class Covers {
  /// In pixels.
  enum Size: Int {
    case small = 200
    case medium = 500
    case large = 1000
  }

  @ObservationIgnored private var client: SubsonicClient?
  @ObservationIgnored private var folder: URL?
  @ObservationIgnored private var loading: [String: Task<UIImage?, Never>] = [:]
  @ObservationIgnored private var colors: [[String]: CoverColors] = [:]
  @ObservationIgnored private let ready = NSCache<NSString, UIImage>()
  @ObservationIgnored private let root: URL

  init(in root: URL = .cachesDirectory.appending(component: "Covers")) {
    self.root = root
    ready.totalCostLimit = Self.mostBytes
  }

  func use(_ client: SubsonicClient?, account: UUID?) {
    self.client = client
    folder = account.map(folder)
    loading = [:]
    colors = [:]
    ready.removeAllObjects()
  }

  func forget(_ account: UUID) {
    let folder = folder(of: account)
    Task { await Self.erase(folder) }
  }

  private func folder(of account: UUID) -> URL { root.appending(component: account.uuidString) }

  /// Only if it can be shown at once.
  func readyImage(_ id: String, _ size: Size) -> UIImage? {
    ready.object(forKey: Self.name(id, size) as NSString)
  }

  func image(_ id: String, _ size: Size) async -> UIImage? {
    if let image = readyImage(id, size) { return image }
    guard let client, let folder else { return nil }
    let name = Self.name(id, size)
    if let task = loading[name] { return await task.value }
    let url = client.coverURL(id, size: size.rawValue)
    let task = Task { await Self.load(url, keptIn: folder.appending(component: name)) }
    loading[name] = task
    let image = await task.value
    // Another account may have come meanwhile.
    guard loading[name] == task else { return nil }
    loading[name] = nil
    if let image {
      let pixels = image.size.width * image.scale * image.size.height * image.scale
      ready.setObject(image, forKey: name as NSString, cost: Int(pixels) * 4)
    }
    return image
  }

  /// Nil if there is no cover.
  func colors(_ id: String) async -> CoverColors? { await colors([id]) }

  /// Those of all the covers together. The ones that cannot be read do not count.
  func colors(_ ids: [String]) async -> CoverColors? {
    if let known = colors[ids] { return known }
    let owner = folder
    let reads = ids.map { id in Task { await image(id, .small) } }
    var images: [UIImage] = []
    for read in reads {
      if let image = await read.value { images.append(image) }
    }
    guard let new = await CoverColors.of(images) else { return nil }
    // Another account may have come meanwhile.
    if folder == owner, images.count == ids.count { colors[ids] = new }
    return new
  }

  /// Makes sure that it can be shown without connection.
  func keep(_ id: String, _ size: Size) async throws {
    guard let client, let folder else { return }
    let url = client.coverURL(id, size: size.rawValue)
    try await Self.keep(url, in: folder.appending(component: Self.name(id, size)))
  }

  private static func name(_ id: String, _ size: Size) -> String {
    SHA256.hash(data: Data("\(size.rawValue)/\(id)".utf8)).map { String(format: "%02x", $0) }
      .joined()
  }

  @concurrent private static func load(_ url: URL, keptIn file: URL) async -> UIImage? {
    if let image = UIImage(contentsOfFile: file.path(percentEncoded: false)) {
      return await image.byPreparingForDisplay()
    }
    guard let (data, _) = try? await session.data(from: url), let image = UIImage(data: data)
    else { return nil }
    write(data, to: file)
    return await image.byPreparingForDisplay()
  }

  @concurrent private static func keep(_ url: URL, in file: URL) async throws {
    if FileManager.default.fileExists(atPath: file.path(percentEncoded: false)) { return }
    let (data, _) = try await session.data(from: url)
    if UIImage(data: data) != nil { write(data, to: file) }
  }

  private nonisolated static func write(_ data: Data, to file: URL) {
    try? FileManager.default.createDirectory(
      at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? data.write(to: file, options: .atomic)
  }

  @concurrent private static func erase(_ folder: URL) async {
    try? FileManager.default.removeItem(at: folder)
  }

  /// The address has the login, so nothing else may keep it.
  private nonisolated static let session = URLSession(configuration: .ephemeral)
  private static let mostBytes = 64 * 1024 * 1024
}
