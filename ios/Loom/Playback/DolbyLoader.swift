import AVFoundation
import LoomCore

/// Gives the files with Dolby sound to AVFoundation, which refuses them when the name or the type that
/// the server gives them is not that of their content.
nonisolated final class DolbyLoader: NSObject, @unchecked Sendable {
  private struct Start {
    let bytes: Data
    let file: DolbyFile
    /// Of the whole file.
    let length: Int
  }

  private struct Load {
    let task: URLSessionDataTask
    /// Nil while it asks for the start of the file.
    let request: AVAssetResourceLoadingRequest?
    let part: Range<Int>
    /// Where the next bytes go.
    var position = 0
    var start = Data()
    /// Of the whole file.
    var length = 0
    var refusal: (any Error)?
  }

  private let url: URL
  // All of this is only touched in `queue`.
  private var start: Start?
  private var local: Data?
  private var waiting: [AVAssetResourceLoadingRequest] = []
  private var loads: [Int: Load] = [:]

  private init(_ url: URL) { self.url = url }

  /// The asset keeps its loader.
  static func asset(_ url: URL, options: [String: Any]) -> AVURLAsset {
    let asset = AVURLAsset(url: address, options: options)
    let loader = DolbyLoader(url)
    asset.resourceLoader.setDelegate(loader, queue: queue)
    objc_setAssociatedObject(asset, &key, loader, .OBJC_ASSOCIATION_RETAIN)
    return asset
  }

  /// The first bytes of the file. Nil if the asset did not need a loader.
  static func start(of asset: AVURLAsset) -> Data? {
    guard let loader = objc_getAssociatedObject(asset, &key) as? DolbyLoader else { return nil }
    return queue.sync { loader.start?.bytes }
  }

  private func askForStart() {
    guard url.isFileURL else { return ask(for: 0..<Self.startLength) }
    do {
      let file = try Data(contentsOf: url, options: .alwaysMapped)
      local = file
      try begin(file.prefix(Self.startLength), of: file.count)
    } catch {
      fail(error)
    }
  }

  private func begin(_ bytes: Data, of length: Int) throws {
    guard let file = DolbyFile(bytes), length > 0 else { throw CocoaError(.fileReadCorruptFile) }
    start = Start(bytes: bytes, file: file, length: length)
    let waiting = waiting
    self.waiting = []
    for request in waiting { answer(request) }
  }

  private func fail(_ error: any Error) {
    let waiting = waiting
    self.waiting = []
    for request in waiting { request.finishLoading(with: error) }
  }

  private func answer(_ request: AVAssetResourceLoadingRequest) {
    guard let start else { return }
    if let information = request.contentInformationRequest {
      information.contentType = start.file.type
      information.contentLength = Int64(start.length)
      information.isByteRangeAccessSupported = true
    }
    guard let asked = request.dataRequest else { return request.finishLoading() }
    let from = min(Int(asked.requestedOffset), start.length)
    let end = asked.requestsAllDataToEndOfResource ? start.length : from + asked.requestedLength
    let part = from..<min(end, start.length)
    let known = local ?? start.bytes
    guard part.upperBound <= known.count else { return ask(for: part, of: request) }
    asked.respond(with: known[part])
    request.finishLoading()
  }

  private func ask(for part: Range<Int>, of request: AVAssetResourceLoadingRequest? = nil) {
    var question = URLRequest(url: url)
    question.setValue(
      "bytes=\(part.lowerBound)-\(part.upperBound - 1)", forHTTPHeaderField: "Range")
    let task = Self.session.dataTask(with: question)
    task.delegate = self
    loads[task.taskIdentifier] = Load(task: task, request: request, part: part)
    task.resume()
  }

  private static let address = URL(string: "loom-dolby://song/song.eac3") ?? URL(filePath: "/")
  private nonisolated(unsafe) static var key: UInt8 = 0
  /// Enough for the first frame of a loose file.
  private static let startLength = 4096
  private static let queue = DispatchQueue(label: "io.github.raloonsoc.loom.dolby")
  private static let session: URLSession = {
    let configuration = URLSessionConfiguration.ephemeral
    configuration.urlCache = nil
    let operations = OperationQueue()
    operations.underlyingQueue = queue
    operations.maxConcurrentOperationCount = 1
    return URLSession(configuration: configuration, delegate: nil, delegateQueue: operations)
  }()
}

nonisolated extension DolbyLoader: AVAssetResourceLoaderDelegate {
  func resourceLoader(
    _ loader: AVAssetResourceLoader,
    shouldWaitForLoadingOfRequestedResource request: AVAssetResourceLoadingRequest
  ) -> Bool {
    if start != nil {
      answer(request)
    } else {
      waiting.append(request)
      if waiting.count == 1 { askForStart() }
    }
    return true
  }

  func resourceLoader(
    _ loader: AVAssetResourceLoader, didCancel request: AVAssetResourceLoadingRequest
  ) {
    waiting.removeAll { $0 === request }
    guard let load = loads.first(where: { $0.value.request === request }) else { return }
    loads[load.key] = nil
    load.value.task.cancel()
  }
}

nonisolated extension DolbyLoader: URLSessionDataDelegate {
  func urlSession(
    _ session: URLSession, dataTask task: URLSessionDataTask, didReceive response: URLResponse,
    completionHandler: @escaping (URLSession.ResponseDisposition) -> Void
  ) {
    let id = task.taskIdentifier
    guard let part = loads[id]?.part, let response = response as? HTTPURLResponse else {
      return completionHandler(.cancel)
    }
    switch response.statusCode {
    case 206:
      let range = response.value(forHTTPHeaderField: "Content-Range")
      loads[id]?.length = range?.split(separator: "/").last.flatMap { Int($0) } ?? 0
      loads[id]?.position = part.lowerBound
    case 200: loads[id]?.length = Int(response.expectedContentLength)
    // The server may be back soon.
    case 500...: loads[id]?.refusal = URLError(.badServerResponse)
    default: loads[id]?.refusal = CocoaError(.fileReadNoSuchFile)
    }
    completionHandler(loads[id]?.refusal == nil ? .allow : .cancel)
  }

  func urlSession(_ session: URLSession, dataTask task: URLSessionDataTask, didReceive data: Data) {
    let id = task.taskIdentifier
    guard let load = loads[id] else { return }
    // A server that knows nothing about parts sends the whole file.
    let bytes = data.dropFirst(max(load.part.lowerBound - load.position, 0))
      .prefix(load.part.upperBound - max(load.position, load.part.lowerBound))
    loads[id]?.position += data.count
    if let request = load.request {
      if !bytes.isEmpty { request.dataRequest?.respond(with: bytes) }
    } else {
      loads[id]?.start += bytes
    }
    if load.position + data.count >= load.part.upperBound { finish(id) }
  }

  func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
    let id = task.taskIdentifier
    finish(id, loads[id]?.refusal ?? error)
  }

  private func finish(_ id: Int, _ error: (any Error)? = nil) {
    guard let load = loads.removeValue(forKey: id) else { return }
    load.task.cancel()
    if let error {
      if let request = load.request { request.finishLoading(with: error) } else { fail(error) }
    } else if let request = load.request {
      request.finishLoading()
    } else {
      do { try begin(load.start, of: load.length) } catch { fail(error) }
    }
  }
}

extension DolbyFile {
  fileprivate nonisolated var type: String {
    switch self {
    case .mp4: "com.apple.m4a-audio"
    case .eac3: "public.enhanced-ac3-audio"
    case .ac3: "public.ac3-audio"
    }
  }
}
