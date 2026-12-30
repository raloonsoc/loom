import LoomCore
import SwiftUI

/// The announcement in Listen now.
struct RecapCard: View {
  let recap: Recap
  let open: () -> Void
  @Environment(Covers.self) private var covers
  @Environment(\.accessibilityReduceMotion) private var isStill
  @State private var isOpen = false

  var body: some View {
    Button(action: open) {
      VStack(alignment: .leading, spacing: 8) {
        Text("Your \(String(recap.year))\nis here").font(.system(size: 44, weight: .bold))
          .foregroundStyle(.white)
        Text("\(count(recap.minutes, "minute")), all in one place").font(.body.weight(.medium))
          .foregroundStyle(Color.deep)
      }
      .multilineTextAlignment(.leading)
      .padding(20)
      .frame(maxWidth: .infinity, minHeight: 290, alignment: .topLeading)
      .background(alignment: .bottomLeading) { fan }
      .overlay(alignment: .bottomTrailing) {
        Image(systemName: "play.fill").font(.title2).foregroundStyle(.white)
          .frame(width: 54, height: 54).background(Color.deep, in: .circle).padding(18)
      }
      .background(Color.loom)
      .clipShape(.rect(cornerRadius: 24))
    }
    .buttonStyle(.plain)
    .dynamicTypeSize(...DynamicTypeSize.xLarge)
    .task(id: recap.year) {
      withAnimation(isStill ? nil : .spring(duration: 0.6, bounce: 0.45)) { isOpen = true }
      // Ready before anyone opens it, and on the phone in case there is no connection then.
      for cover in [recap.artist.picture].compactMap(\.self) + recap.covers {
        try? await covers.keep(cover, .large)
      }
    }
  }

  private var fan: some View {
    ZStack(alignment: .bottomLeading) {
      ForEach(Array(recap.covers.prefix(3).enumerated()), id: \.element) { place, cover in
        CoverView(id: cover, size: .large, corner: 12).frame(width: 124, height: 124)
          .rotationEffect(.degrees(isOpen ? Double(-7 + 9 * place) : 0))
          .offset(x: isOpen ? CGFloat(20 + 86 * place) : 20, y: isOpen ? 34 : 124)
      }
    }
  }
}

extension Color {
  static let loom = Color(rgb: 0x8BD14A)
  /// Written on the green of Loom.
  static let deep = Color(rgb: 0x14230A)
}
