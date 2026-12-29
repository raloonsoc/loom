import Foundation

struct Track: Hashable, Sendable {
  let id: String
  let url: URL
  var duration: TimeInterval?
  var volume: Float = 1
}
