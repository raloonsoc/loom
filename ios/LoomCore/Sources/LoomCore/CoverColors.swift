import Foundation

public struct RGB: Hashable, Sendable {
  public let red: Int
  public let green: Int
  public let blue: Int

  public init(red: Int, green: Int, blue: Int) {
    self.red = red
    self.green = green
    self.blue = blue
  }

  public init(hex: UInt32) {
    self.init(red: Int(hex >> 16 & 0xFF), green: Int(hex >> 8 & 0xFF), blue: Int(hex & 0xFF))
  }

  /// From 1 to 21, as WCAG measures it.
  public func contrast(with other: RGB) -> Double {
    (max(light, other.light) + 0.05) / (min(light, other.light) + 0.05)
  }

  fileprivate var light: Double {
    func part(_ value: Int) -> Double {
      let share = Double(value) / 255
      return share <= 0.03928 ? share / 12.92 : pow((share + 0.055) / 1.055, 2.4)
    }
    return 0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue)
  }

  /// How far it is from grey, black and white.
  fileprivate var vividness: Double {
    Double(max(red, green, blue) - min(red, green, blue)) / 255
  }

  /// Similar colors have the same one.
  fileprivate var family: Int {
    let red = red >> 5
    let green = green >> 5
    let blue = blue >> 5
    return red << 6 | green << 3 | blue
  }

  fileprivate func distance(to other: RGB) -> Int {
    abs(red - other.red) + abs(green - other.green) + abs(blue - other.blue)
  }

  fileprivate func covered(by other: RGB, _ share: Double) -> RGB {
    func part(_ under: Int, _ over: Int) -> Int {
      Int((Double(under) + Double(over - under) * share).rounded())
    }
    return RGB(
      red: part(red, other.red), green: part(green, other.green), blue: part(blue, other.blue))
  }

  /// Under white text over a cover of this color, on both themes.
  public var panel: RGB { Ground.dark.surface.covered(by: self, 0.18) }
}

/// What everything is drawn on in each theme.
public struct Ground: Equatable, Sendable {
  public let page: RGB
  public let surface: RGB
  public let raised: RGB
  public let muted: RGB
  /// The accent while no cover gives one.
  public let green: RGB
  private let rowShare: Double

  public static let dark = Ground(
    page: RGB(hex: 0x0D0D0F), surface: RGB(hex: 0x17171A), raised: RGB(hex: 0x242429),
    muted: RGB(hex: 0xA8A8B1),
    green: RGB(hex: 0x8BD14A), rowShare: 0.15)
  public static let light = Ground(
    page: RGB(hex: 0xF7F6F3), surface: RGB(hex: 0xFFFFFF), raised: RGB(hex: 0xFFFFFF),
    muted: RGB(hex: 0x5F5F66),
    green: RGB(hex: 0x407111), rowShare: 0.12)

  public var surfaces: [RGB] { [page, surface, raised] }

  /// Behind the song that plays, whose title has the accent. On `page` if it is another.
  public func row(_ accent: RGB, on page: RGB? = nil) -> RGB {
    (page ?? self.page).covered(by: accent, rowShare)
  }

  /// What a color of a cover lights the page with. Pale enough on each theme for small text to be
  /// read on it.
  public func glow(_ tone: RGB) -> RGB {
    tinted(tone, stride(from: 42, to: 0, by: -2)) {
      muted.contrast(with: $0) >= CoverColors.leastContrast
    }
  }

  /// The page under the most of a tone, among some percentages of it, that can be read.
  fileprivate func tinted(
    _ tone: RGB, _ shares: StrideTo<Int>, isReadable: (RGB) -> Bool
  ) -> RGB {
    var light = HSL(tone)
    // A dark color would only dirty a white page.
    if self == .light { light.lightness = max(light.lightness, 0.72) }
    let color = light.rgb
    for share in shares {
      let tinted = page.covered(by: color, Double(share) / 100)
      if isReadable(tinted) { return tinted }
    }
    return page
  }
}

/// Three colors of a cover that are common, vivid and unlike each other. The rule is the one of the
/// Android app: both check `cover-accents.json`.
public struct CoverColors: Equatable, Sendable {
  public let all: [RGB]

  private static let unlike = 70
  /// Below this a cover is told apart by its greys, and its accent would look like plain text.
  private static let leastVivid = 0.22
  fileprivate static let leastContrast = 4.5
  private static let step = 0.01

  private struct Ranked: Comparable {
    let color: RGB
    let weight: Double
    let family: Int

    init(_ group: [RGB], family: Int) {
      let count = group.count
      color = RGB(
        red: group.reduce(0) { $0 + $1.red } / count,
        green: group.reduce(0) { $0 + $1.green } / count,
        blue: group.reduce(0) { $0 + $1.blue } / count)
      weight = Double(count) * (0.15 + color.vividness)
      self.family = family
    }

    /// A tie always gives the same color.
    static func < (one: Ranked, other: Ranked) -> Bool {
      one.weight == other.weight ? one.family < other.family : one.weight > other.weight
    }
  }

  /// Nil for an empty picture.
  public init?(_ pixels: [RGB]) {
    let groups = Dictionary(grouping: pixels, by: \.family)
    var ranked: [Ranked] = []
    for (family, group) in groups { ranked.append(Ranked(group, family: family)) }
    ranked.sort()
    guard let first = ranked.first?.color else { return nil }
    var chosen = [first]
    for color in ranked.map(\.color)
    where chosen.count < 3 && chosen.allSatisfy({ $0.distance(to: color) > Self.unlike }) {
      chosen.append(color)
    }
    all = chosen + Array(repeating: first, count: 3 - chosen.count)
  }

  /// The whole page of an album, with the tone of its cover. The accent there is the one for this page.
  public func page(on ground: Ground) -> RGB {
    ground.tinted(all[0], stride(from: 20, to: 0, by: -1)) { page in
      let accent = accent(on: ground, page: page) ?? ground.green
      return ground.muted.contrast(with: page) >= Self.leastContrast
        && accent.contrast(with: ground.row(accent, on: page)) >= Self.leastContrast
    }
  }

  /// The most vivid one, made lighter or darker until it can be read, also on `page` if it is not the
  /// usual one. Nil if none is vivid enough.
  public func accent(on ground: Ground, page: RGB? = nil) -> RGB? {
    let vivid = all.dropFirst().reduce(all[0]) { $1.vividness > $0.vividness ? $1 : $0 }
    guard vivid.vividness >= Self.leastVivid else { return nil }
    var color = HSL(vivid)
    color.saturation = max(color.saturation, 0.55)
    let isDark = ground == .dark
    color.lightness = isDark ? max(color.lightness, 0.6) : min(color.lightness, 0.45)
    while color.lightness > 0, color.lightness < 1 {
      let accent = color.rgb
      let under = ground.surfaces + [page ?? ground.page, ground.row(accent, on: page)]
      let isReadable = under.allSatisfy { accent.contrast(with: $0) >= Self.leastContrast }
      if isReadable { return accent }
      color.lightness += isDark ? Self.step : -Self.step
    }
    return nil
  }
}

/// What is on in the player, over the colors that drift behind it.
extension CoverColors {
  /// What an icon needs, which is less than text. With more, the accent would be almost black in the
  /// light theme.
  private static let leastIconContrast = 3.0
  /// Where shuffle and repeat are, in parts of the screen, and how wide it is for its height.
  private static let modes = (
    across: [0.1, 0.3, 0.5, 0.7, 0.9], down: [0.72, 0.82, 0.92], shapes: [0.46, 1 / 0.46]
  )
  private static let turns = (0..<24).map { Double($0) / 24 }

  /// The accent of the app, made lighter or darker if it could not be seen there.
  public func modeAccent(on ground: Ground) -> RGB {
    let accent = accent(on: ground) ?? ground.green
    let hardest = hardestBehindModes(on: ground)
    let isDark = ground == .dark
    var color = HSL(accent)
    var seen = accent
    while seen.contrast(with: hardest) < Self.leastIconContrast {
      color.lightness += isDark ? Self.step : -Self.step
      guard color.lightness > 0, color.lightness < 1 else { break }
      seen = color.rgb
    }
    return seen
  }

  /// The brightest color in the dark theme and the darkest one in the light theme.
  private func hardestBehindModes(on ground: Ground) -> RGB {
    var all: [RGB] = []
    for shape in Self.modes.shapes {
      for turn in Self.turns {
        for x in Self.modes.across {
          for y in Self.modes.down {
            all.append(behind(x: x, y: y, at: turn, shape: shape, on: ground))
          }
        }
      }
    }
    let sorted = all.map { ($0, $0.light) }
    let hardest =
      ground == .dark
      ? sorted.max { $0.1 < $1.1 } : sorted.min { $0.1 < $1.1 }
    return hardest?.0 ?? ground.page
  }

  /// The background of the player at a place, in parts of the screen, as `Drift` draws it.
  func behind(x: Double, y: Double, at turn: Double, shape: Double, on ground: Ground) -> RGB {
    var color = ground.page.covered(by: all[0], Drift.wash(on: ground))
    for i in Drift.colors {
      let middle = Drift.center(of: i, at: turn)
      let across = (x - middle.x) * min(shape, 1)
      let down = (y - middle.y) * min(1 / shape, 1)
      let distance = (across * across + down * down).squareRoot() / Drift.radius
      color = color.covered(
        by: all[i], Drift.strength(of: i, on: ground) * Drift.rest(at: distance))
    }
    return color.covered(by: ground.page, Drift.veil(on: ground))
  }
}

/// The hue goes from 0 to 6, and the rest from 0 to 1.
private struct HSL {
  var hue: Double
  var saturation: Double
  var lightness: Double

  init(_ color: RGB) {
    let red = Double(color.red) / 255
    let green = Double(color.green) / 255
    let blue = Double(color.blue) / 255
    let most = max(red, green, blue)
    let spread = most - min(red, green, blue)
    lightness = most - spread / 2
    guard spread > 0 else {
      hue = 0
      saturation = 0
      return
    }
    hue =
      switch most {
      case red: Self.turn((green - blue) / spread)
      case green: (blue - red) / spread + 2
      default: (red - green) / spread + 4
      }
    saturation = spread / (1 - abs(2 * lightness - 1))
  }

  var rgb: RGB {
    let spread = saturation * (1 - abs(2 * lightness - 1))
    func part(_ shift: Double) -> Int {
      let away = abs(Self.turn(hue + shift) - 3) - 1
      return Int(((lightness + spread * (min(max(away, 0), 1) - 0.5)) * 255).rounded())
    }
    return RGB(red: part(0), green: part(4), blue: part(2))
  }

  private static func turn(_ hue: Double) -> Double {
    let rest = hue.truncatingRemainder(dividingBy: 6)
    return rest < 0 ? rest + 6 : rest
  }
}
