import Foundation
import OSLog
import Synchronization

/// A song that has to come to the phone.
nonisolated struct Transfer: Codable, Hashable, Sendable {
  let account: UUID
  let song: String
  /// Where it goes. Its folder has to exist: without it, nobody wants the song anymore.
  let file: String
}

/// Brings files from the server. The system does it, so it goes on with the screen locked and even if
/// iOS closes the app.
final class Transfers {
  enum Event: Sendable {
    case arrived(Transfer, bytes: Int)
    case failed(Transfer)
  }

  /// Told what happens while the app runs. The rest is known by looking at the files.
  var on: ((Event) -> Void)?

  private let session: URLSession
  private let receiver: Receiver
  private var listening: Task<Void, Never>?

  init(
    _ configuration: URLSessionConfiguration = .downloads,
    in root: URL = .applicationSupportDirectory
  ) {
    let (events, sender) = AsyncStream.makeStream(of: Event.self)
    receiver = Receiver(root, sender)
    configuration.httpMaximumConnectionsPerHost = Self.atOnce
    session = URLSession(configuration: configuration, delegate: receiver, delegateQueue: nil)
    listening = Task { [weak self] in
      for await event in events { self?.on?(event) }
    }
  }

  isolated deinit {
    listening?.cancel()
    session.invalidateAndCancel()
  }

  /// Those of an account that have not ended.
  func pending(of account: UUID) async -> Set<Transfer> {
    Set(await tasks(of: account).map(\.transfer))
  }

  /// `usesMobileData` cannot change once it starts.
  @concurrent func start(_ transfers: [(Transfer, URL)], usesMobileData: Bool) async {
    for (transfer, url) in transfers {
      var request = URLRequest(url: url)
      request.allowsExpensiveNetworkAccess = usesMobileData
      let task = session.downloadTask(with: request)
      task.transfer = transfer
      task.resume()
    }
  }

  /// All of them, unless only those of some songs.
  func cancel(_ account: UUID, only songs: Set<String>? = nil) async {
    for (task, transfer) in await tasks(of: account)
    where songs?.contains(transfer.song) ?? true { task.cancel() }
  }

  @concurrent private func tasks(
    of account: UUID
  ) async -> [(task: URLSessionTask, transfer: Transfer)] {
    await session.allTasks.compactMap { task in
      guard task.state != .canceling, task.state != .completed, let transfer = task.transfer,
        transfer.account == account
      else { return nil }
      return (task, transfer)
    }
  }

  /// iOS has opened the app because everything has ended, and waits for this.
  func finish() async { await receiver.allReceived() }

  private static let atOnce = 3
}

extension URLSessionConfiguration {
  nonisolated static var downloads: URLSessionConfiguration {
    let configuration = background(withIdentifier: downloadsName)
    configuration.sessionSendsLaunchEvents = true
    configuration.urlCache = nil
    return configuration
  }

  nonisolated static let downloadsName = "io.github.raloonsoc.loom.downloads"
}

extension URLSessionTask {
  /// Kept by the system with the task, also when the app is closed.
  fileprivate nonisolated var transfer: Transfer? {
    get {
      taskDescription.flatMap { try? JSONDecoder().decode(Transfer.self, from: Data($0.utf8)) }
    }
    set {
      taskDescription = newValue.flatMap { try? JSONEncoder().encode($0) }
        .map { String(decoding: $0, as: UTF8.self) }
    }
  }
}

private nonisolated final class Receiver: NSObject, URLSessionDownloadDelegate, Sendable {
  private let root: URL
  private let sender: AsyncStream<Transfers.Event>.Continuation
  private let ends = AsyncStream.makeStream(of: Void.self, bufferingPolicy: .bufferingNewest(1))

  init(_ root: URL, _ sender: AsyncStream<Transfers.Event>.Continuation) {
    self.root = root
    self.sender = sender
  }

  func allReceived() async { for await _ in ends.stream { return } }

  func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
    ends.continuation.yield()
  }

  /// The file is gone when this returns.
  func urlSession(
    _ session: URLSession, downloadTask: URLSessionDownloadTask,
    didFinishDownloadingTo location: URL
  ) {
    guard let transfer = downloadTask.transfer else { return }
    let bytes = (try? location.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
    guard Self.isMusic(downloadTask.response), bytes > 0 else {
      sender.yield(.failed(transfer))
      return
    }
    let place = Downloads.folder(of: transfer.account, in: root)
      .appending(component: transfer.file)
    do {
      try? FileManager.default.removeItem(at: place)
      try FileManager.default.moveItem(at: location, to: place)
      sender.yield(.arrived(transfer, bytes: bytes))
    } catch {
      Self.log.error("A downloaded song cannot be kept: \(error)")
      sender.yield(.failed(transfer))
    }
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    guard let error, let transfer = task.transfer else { return }
    if (error as? URLError)?.code != .cancelled { sender.yield(.failed(transfer)) }
  }

  /// Servers say what went wrong with a text, and often as if all was well.
  private static func isMusic(_ response: URLResponse?) -> Bool {
    guard let response = response as? HTTPURLResponse, (200...299).contains(response.statusCode)
    else { return false }
    let type = response.mimeType?.lowercased() ?? ""
    return !type.hasPrefix("text/") && !type.contains("json") && !type.contains("xml")
  }

  private static let log = Logger(subsystem: "io.github.raloonsoc.loom", category: "Transfers")
}
