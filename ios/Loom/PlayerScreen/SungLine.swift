import LoomCore
import SwiftUI

/// The line being sung, lit up to where the voice is.
struct SungLine: View {
  let line: LyricLine
  @Environment(Playback.self) private var playback
  @Environment(\.dynamicTypeSize) private var textSize
  @State private var clock = Clock()

  static let size: CGFloat = 31
  static let font = Font.loom(size, relativeTo: .title, .bold)
  static let tracking: CGFloat = -0.025 * size

  private final class Clock {
    var smooth = SmoothClock()
  }

  var body: some View {
    let sweep = Sweep(line, widths: widths)
    // Sixty times a second is already smooth; faster screens would only draw it twice.
    TimelineView(
      .animation(minimumInterval: 1 / 60, paused: !playback.isPlaying || playback.isWaiting)
    ) { time in
      let now = clock.smooth.at(
        frame: time.date.timeIntervalSinceReferenceDate * 1000,
        player: Int(playback.position * 1000))
      Text(line.text).textRenderer(Light(sung: place(sweep.at(now))))
    }
  }

  /// How much each character takes on screen.
  private var widths: [Double] {
    let size = UIFontMetrics(forTextStyle: .title1).scaledValue(
      for: Self.size,
      compatibleWith: UITraitCollection(
        preferredContentSizeCategory: UIContentSizeCategory(textSize)))
    let font = UIFont.loom(size, .bold)
    return line.text.map { String($0).size(withAttributes: [.font: font]).width }
  }

  /// SwiftUI counts in UTF-16.
  private func place(_ characters: Double) -> Double {
    let whole = Int(characters)
    let text = line.text
    let index = text.index(text.startIndex, offsetBy: min(whole, text.count))
    let start = Double(text.utf16.distance(from: text.startIndex, to: index))
    guard index < text.endIndex else { return start }
    return start + (characters - Double(whole)) * Double(text[index].utf16.count)
  }

  private struct Light: TextRenderer {
    let sung: Double
    private static let edge = 14.0

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
      guard let zero = layout.first?.first?.characterIndices.first else { return }
      for row in layout {
        let places = row.flatMap(\.characterIndices).map { zero.distance(to: $0) }
        guard let first = places.min(), let last = places.max() else { continue }
        if sung > Double(last) + 1 {
          context.draw(row)
          continue
        }
        var dim = context
        dim.opacity = Lyrics.unsung
        dim.draw(row)
        guard sung > Double(first), let (voice, goesBack) = voice(in: row, from: zero) else {
          continue
        }
        let bounds = row.typographicBounds.rect
        // The whole edge starts outside the row and ends outside it, so nothing lights up at once.
        let part = (voice - bounds.minX) / max(bounds.width, 1)
        let x = voice + Self.edge * (2 * part - 1)
        let edge = goesBack ? -Self.edge : Self.edge
        var lit = context
        lit.clipToLayer { mask in
          mask.fill(
            Path(bounds.insetBy(dx: -40, dy: -20)),
            with: .linearGradient(
              Gradient(colors: [.white, .clear]), startPoint: CGPoint(x: x - edge, y: 0),
              endPoint: CGPoint(x: x + edge, y: 0)))
        }
        lit.draw(row)
      }
    }

    /// Where it is, and whether it is in words that are read from right to left.
    private func voice(
      in row: Text.Layout.Line, from zero: Text.Layout.CharacterIndex
    ) -> (Double, Bool)? {
      for run in row {
        for slice in run {
          let places = slice.characterIndices.map { zero.distance(to: $0) }
          guard let first = places.min(), let last = places.max(),
            sung >= Double(first), sung <= Double(last) + 1
          else { continue }
          let bounds = slice.typographicBounds.rect
          let done = bounds.width * (sung - Double(first)) / Double(last + 1 - first)
          let goesBack = run.layoutDirection == .rightToLeft
          return (goesBack ? bounds.maxX - done : bounds.minX + done, goesBack)
        }
      }
      return nil
    }
  }
}
