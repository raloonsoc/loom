import SwiftUI
import Testing
import UIKit

@testable import Loom

@MainActor struct FontTests {
  private func height(_ font: Font, _ size: DynamicTypeSize) -> CGFloat {
    let text = Text("Loom").font(font).environment(\.dynamicTypeSize, size)
    return UIHostingController(rootView: text).sizeThatFits(in: UIView.layoutFittingExpandedSize)
      .height
  }

  @Test(arguments: LoomFont.allCases) func theFontIsInTheApp(_ weight: LoomFont) {
    #expect(UIFont(name: weight.rawValue, size: 17)?.fontName == weight.rawValue)
  }

  @Test func theLargestTextSizeEnlargesEveryStyle() {
    for style in Font.TextStyle.allCases {
      for weight in LoomFont.allCases {
        let font = Font.loom(style, weight)
        #expect(height(font, .accessibility5) > height(font, .large) * 1.2, "\(style) \(weight)")
      }
    }
  }

  @Test func whatIsMeasuredIsWhatIsDrawn() {
    let drawn = UIHostingController(
      rootView: Text(verbatim: "Good evening 1:10").font(SungLine.font)
        .environment(\.dynamicTypeSize, .large)
    ).sizeThatFits(in: UIView.layoutFittingExpandedSize).width
    let measured = "Good evening 1:10".size(withAttributes: [
      .font: UIFont.loom(SungLine.size, .bold)
    ]).width
    #expect(abs(drawn - measured) < 1)
  }

  @Test func evenDigitsTakeTheSameRoom() {
    let font = UIFont.loom(40, .bold).withEvenDigits
    #expect(font.fontName == LoomFont.bold.rawValue)
    let widths = ["1111", "8888"].map { $0.size(withAttributes: [.font: font]).width }
    #expect(abs(widths[0] - widths[1]) < 0.1)
  }
}
