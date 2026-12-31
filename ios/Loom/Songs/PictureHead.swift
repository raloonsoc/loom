import SwiftUI

/// The picture of an album or an artist from edge to edge, that turns into the page under the title.
struct PictureHead<Facts: View, Buttons: View>: View {
  let title: String
  let picture: String?
  /// Instead of a picture.
  let icon: ImageResource
  let page: Color
  @ViewBuilder let facts: Facts
  @ViewBuilder let buttons: Buttons

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Text(title).font(.loom(.largeTitle, .bold)).tracking(-0.95).lineLimit(4)
        .accessibilityAddTraits(.isHeader)
      facts.font(.loom(.callout)).foregroundStyle(Color.muted).padding(.top, 4)
      HStack(spacing: 10) { buttons }.padding(.top, 16)
    }
    .padding(.horizontal, 20)
    .padding(.top, HeadSize.titleTop)
    .frame(maxWidth: .infinity, alignment: .leading)
    .background(alignment: .top) { cover }
  }

  private var cover: some View {
    Color.clear
      .frame(height: HeadSize.picture)
      .overlay {
        CoverView(id: picture, size: .large, corner: 0, icon: icon, iconScale: 0.24)
          .scaledToFill()
      }
      .clipped()
      .overlay { fade }
      // It grows when it is pulled, so nothing is seen over it.
      .visualEffect { cover, place in
        let pulled = max(place.frame(in: .scrollView).minY, 0)
        return cover.scaleEffect(
          (HeadSize.picture + pulled) / HeadSize.picture, anchor: .bottom)
      }
  }

  private var fade: some View {
    LinearGradient(
      stops: [
        .init(color: page.opacity(0.5), location: 0), .init(color: page.opacity(0), location: 0.25),
        .init(color: page.opacity(0), location: 0.45),
        .init(color: page.opacity(0.4), location: 0.6),
        .init(color: page.opacity(0.84), location: 0.74), .init(color: page, location: 0.94),
      ], startPoint: .top, endPoint: .bottom)
  }
}

nonisolated enum HeadSize {
  static let picture: CGFloat = 400
  static let titleTop: CGFloat = 286
  /// How far a page goes before the bar covers its title.
  static let titleEnd: CGFloat = 220
  static let cover: CGFloat = 140
}

private struct BarTitle: ViewModifier {
  let title: String
  let end: CGFloat
  /// Nil to follow the page.
  let isShown: Bool?
  @State private var isPast = false

  func body(content: Content) -> some View {
    content
      .onScrollGeometryChange(for: Bool.self) {
        $0.contentOffset.y + $0.contentInsets.top > end
      } action: {
        isPast = $1
      }
      .navigationTitle(title)
      .navigationBarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .principal) {
          let isShown = isShown ?? isPast
          Text(title).font(.loom(.headline, .semibold)).lineLimit(1)
            .opacity(isShown ? 1 : 0).accessibilityHidden(!isShown)
            .animation(.easeOut(duration: 0.2), value: isShown)
        }
      }
  }
}

extension View {
  /// The title goes to the bar once the one of the page has been moved over its `end`.
  func barTitle(_ title: String, after end: CGFloat, isShown: Bool? = nil) -> some View {
    modifier(BarTitle(title: title, end: end, isShown: isShown))
  }
}
