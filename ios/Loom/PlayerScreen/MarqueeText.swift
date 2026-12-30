import LoomCore
import SwiftUI

/// One line that slides while the music plays, if it does not fit.
struct MarqueeText: View {
  let text: String
  /// Something covers it.
  var isHidden = false
  @Environment(Playback.self) private var playback
  @Environment(\.accessibilityReduceMotion) private var isStill
  @State private var room = 0.0
  @State private var width = 0.0

  init(_ text: String, isHidden: Bool = false) {
    self.text = text
    self.isHidden = isHidden
  }

  var body: some View {
    let slides = room > 0 && width > room + 0.5 && playback.isPlaying && !isStill && !isHidden
    Text(text)
      .lineLimit(1)
      .opacity(slides ? 0 : 1)
      .frame(maxWidth: .infinity, alignment: .leading)
      .onGeometryChange(for: Double.self) {
        $0.size.width
      } action: {
        room = $0
      }
      .background {
        Text(text).fixedSize().hidden()
          .onGeometryChange(for: Double.self) {
            $0.size.width
          } action: {
            width = $0
          }
      }
      .overlay(alignment: .leading) {
        if slides { Strip(text: text, width: width).id(text) }
      }
      .clipped()
      .accessibilityElement(children: .ignore)
      .accessibilityLabel(text)
  }

  private struct Strip: View {
    let text: String
    let width: Double
    @State private var start = Date.now

    var body: some View {
      TimelineView(.animation(minimumInterval: 1 / 30)) { time in
        HStack(spacing: Marquee.gap) {
          Text(text)
          Text(text)
        }
        .fixedSize()
        .offset(x: -Marquee.offset(after: max(time.date.timeIntervalSince(start), 0), width: width))
      }
    }
  }
}
