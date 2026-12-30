import Foundation
import ImageIO
import UniformTypeIdentifiers

/// A picture that someone has chosen, small enough for a server.
nonisolated enum CoverPicture {
  struct Unreadable: LocalizedError {
    var errorDescription: String? { "That picture can't be read" }
  }

  @concurrent static func jpeg(from data: Data) async throws -> Data {
    let options: [CFString: Any] = [
      kCGImageSourceCreateThumbnailFromImageAlways: true,
      // Photos are often kept on their side.
      kCGImageSourceCreateThumbnailWithTransform: true,
      kCGImageSourceThumbnailMaxPixelSize: largest,
    ]
    let jpeg = NSMutableData()
    guard let source = CGImageSourceCreateWithData(data as CFData, nil),
      let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary),
      let file = CGImageDestinationCreateWithData(
        jpeg, UTType.jpeg.identifier as CFString, 1, nil)
    else { throw Unreadable() }
    let quality = [kCGImageDestinationLossyCompressionQuality: 0.9]
    CGImageDestinationAddImage(file, image, quality as CFDictionary)
    guard CGImageDestinationFinalize(file) else { throw Unreadable() }
    return jpeg as Data
  }

  /// In pixels.
  private static let largest = 1400
}
