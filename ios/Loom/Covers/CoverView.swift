import LoomCore
import SwiftUI

/// A square cover, or an icon while there is none.
struct CoverView: View {
  let id: String?
  var size = Covers.Size.small
  var corner: CGFloat = 8
  /// Instead of a cover.
  var icon = ImageResource.musicNote01
  var iconScale: CGFloat = 0.42
  @Environment(Covers.self) private var covers
  @State private var found: Found?

  private struct Found {
    let id: String
    let image: UIImage
  }

  private var image: UIImage? {
    guard let id else { return nil }
    return found.flatMap { $0.id == id ? $0.image : nil } ?? covers.readyImage(id, size)
      ?? covers.readyImage(id, .small)
  }

  var body: some View {
    Color.surface
      .overlay {
        if let image {
          Image(uiImage: image).resizable().scaledToFill()
        } else {
          Image(icon).resizable().scaledToFit()
            .foregroundStyle(Color.muted).scaleEffect(iconScale)
        }
      }
      .aspectRatio(1, contentMode: .fit)
      .clipShape(.rect(cornerRadius: corner))
      .accessibilityHidden(true)
      .task(id: id) {
        guard let id, let image = await covers.image(id, size) else { return }
        found = Found(id: id, image: image)
      }
  }
}
