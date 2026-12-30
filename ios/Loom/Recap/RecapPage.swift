import LoomCore
import SwiftUI

/// One screen of the summary.
enum RecapPage: Hashable {
  case days, star, topSongs
  case streak(Recap.Streak)
  case hours
  case craze(Recap.Craze)
  case months, share

  /// Those with something to tell.
  static func all(of recap: Recap) -> [RecapPage] {
    var pages: [RecapPage] = [.days, .star, .topSongs]
    if let streak = recap.streak { pages.append(.streak(streak)) }
    pages.append(.hours)
    if let craze = recap.craze { pages.append(.craze(craze)) }
    if recap.months.compactMap(\.self).count >= 3 { pages.append(.months) }
    return pages + [.share]
  }

  var back: Color {
    switch self {
    case .days: .loom
    case .star: Color(rgb: 0x17171A)
    case .topSongs: Color(rgb: 0x3A1206)
    case .streak: Color(rgb: 0x6A35D9)
    case .hours: Color(rgb: 0x141A4D)
    case .craze: Color(rgb: 0x0B5D4E)
    case .months: Color(rgb: 0xF5F5F7)
    case .share: Color(rgb: 0x0D0D0F)
    }
  }

  /// The color of what is written on it.
  var ink: Color {
    switch self {
    case .days: .deep
    case .months: Color(rgb: 0x18181B)
    default: .white
    }
  }

  var isPale: Bool { self == .days || self == .months }

  var seconds: TimeInterval {
    switch self {
    case .days, .months: 9
    case .topSongs: 10
    default: 8
    }
  }

  /// What is heard. Without one, whatever was playing goes on.
  func song(of recap: Recap) -> Song? {
    let place: Int
    switch self {
    case .star: return recap.artist.best
    case .craze(let craze): return craze.song
    case .hours: return nil
    case .topSongs, .share: place = 0
    case .days: place = 1
    case .streak: place = 2
    case .months: place = 3
    }
    return recap.songs.indices.contains(place) ? recap.songs[place].song : nil
  }
}

struct RecapPageView: View {
  let page: RecapPage
  let recap: Recap
  let moment: Moment
  /// The covers of the poster, by their id.
  let pictures: [String: UIImage]

  var body: some View {
    if page == .star { StarPicture(recap: recap, moment: moment) }
    VStack(alignment: .leading, spacing: 0) {
      switch page {
      case .days: DaysPage(recap: recap, moment: moment)
      case .star: StarPage(recap: recap, moment: moment)
      case .topSongs: TopSongsPage(recap: recap, moment: moment)
      case .streak(let streak): StreakPage(streak: streak, year: recap.year, moment: moment)
      case .hours: HoursPage(hours: recap.hours, moment: moment)
      case .craze(let craze): CrazePage(craze: craze, moment: moment)
      case .months: MonthsPage(months: recap.months, moment: moment)
      case .share: SharePage(recap: recap, moment: moment, pictures: pictures)
      }
    }
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
    .padding(.horizontal, RecapStory.margin)
    .padding(.top, 66)
    .padding(.bottom, 14)
  }
}

// MARK: - Pieces

extension View {
  /// Comes up into its place at `from`.
  fileprivate func rise(_ moment: Moment, _ from: TimeInterval) -> some View {
    let part = moment.at(from)
    return opacity(part).offset(y: (1 - part) * 44)
  }

  /// From one side of the screen to the other, over the margins of the page.
  fileprivate func wide() -> some View { padding(.horizontal, -RecapStory.margin) }

  fileprivate func note() -> some View { font(.system(size: 18, weight: .medium)).lineSpacing(3) }
}

/// As large as fits in some lines without breaking a word.
private struct Huge: View {
  let text: String
  let size: CGFloat
  let width: CGFloat
  var lines = 1
  /// What is shown while it counts up to the text.
  var shown: String?

  private struct Asked: Hashable {
    let text: String
    let size: CGFloat
    let width: CGFloat
    let lines: Int
  }

  /// It is drawn many times a second, and measuring is slow.
  private static var known: [Asked: CGFloat] = [:]

  var body: some View {
    let size = fitting
    Text(shown ?? text).font(.system(size: size, weight: .bold)).kerning(-0.035 * size)
      .monospacedDigit()
      .lineLimit(lines).lineHeight(.multiple(factor: 1.04)).fixedSize(
        horizontal: false, vertical: true
      )
      .frame(maxWidth: .infinity, alignment: .leading)
      .accessibilityLabel(text)
  }

  private var fitting: CGFloat {
    let asked = Asked(text: text, size: size, width: width, lines: lines)
    if let known = Self.known[asked] { return known }
    let words = text.split(whereSeparator: \.isWhitespace).map(String.init)
    var size = size
    while size > 20, !fits(words, size) { size *= 0.94 }
    Self.known[asked] = size
    return size
  }

  private func fits(_ words: [String], _ size: CGFloat) -> Bool {
    let style: [NSAttributedString.Key: Any] = [
      .font: UIFont.monospacedDigitSystemFont(ofSize: size, weight: .bold),
      .kern: -0.035 * size,
    ]
    func box(_ text: String, _ width: CGFloat) -> CGSize {
      text.boundingRect(
        with: CGSize(width: width, height: .greatestFiniteMagnitude),
        options: .usesLineFragmentOrigin, attributes: style, context: nil
      ).size
    }
    let line = box("X", .greatestFiniteMagnitude).height
    return words.allSatisfy { box($0, .greatestFiniteMagnitude).width <= width }
      && box(text, width).height < line * (CGFloat(lines) + 0.5)
  }
}

/// Counts up to `value` as the page starts.
private struct Counting: View {
  let value: Int
  let moment: Moment
  let from: TimeInterval
  var length: TimeInterval = 2.2
  var size: CGFloat = 76
  let text: (Int) -> String

  var body: some View {
    let part = moment.at(from, length)
    let now = part >= 1 ? value : Int(Double(value) * part)
    Huge(text: text(value), size: size, width: moment.width, shown: text(now))
      .foregroundStyle(.white)
      .rise(moment, from)
  }
}

/// A cover that fills whatever place it has.
private struct FillingCover: View {
  let id: String?
  var icon = "music.note"
  var scale = 1.0

  var body: some View {
    GeometryReader { space in
      let side = max(space.size.width, space.size.height)
      CoverView(id: id, size: .large, corner: 0, icon: icon)
        .frame(width: side, height: side).scaleEffect(scale)
        .position(x: space.size.width / 2, y: space.size.height / 2)
    }
    .clipped()
  }
}

private let faint = Color.white.opacity(0.72)

extension LocalDate {
  /// Like "3 March".
  fileprivate var long: String { formatted("d MMMM") }
  fileprivate var short: String { formatted("d MMM") }

  private func formatted(_ format: String) -> String {
    let formatter = DateFormatter()
    formatter.locale = Locale(identifier: "en_US_POSIX")
    formatter.timeZone = .gmt
    formatter.dateFormat = format
    return formatter.string(from: start(in: .gmt))
  }
}

// MARK: - Pages

private struct DaysPage: View {
  let recap: Recap
  let moment: Moment

  var body: some View {
    let most = max(recap.days.max() ?? 1, 0.1)
    let best = recap.days.firstIndex(of: recap.days.max() ?? 0) ?? 0
    ZStack {
      Canvas { context, size in
        let unit = min(size.width, size.height) / 360
        let radius = 88 * unit
        let center = CGPoint(x: size.width / 2, y: size.height / 2)
        // It grows around like the hand of a clock, and then hardly moves.
        let grown = moment.at(0.2, 2.4)
        let hand = grown * Double(recap.days.count + 24)
        let turn = moment.now * 1.2 - (1 - grown) * 50
        func line(_ day: Int, _ length: Double, _ color: Color, _ width: Double) {
          let angle = (Double(day) * 360 / Double(recap.days.count) + turn - 90) * .pi / 180
          let way = CGPoint(x: cos(angle), y: sin(angle))
          let end = radius + length * unit
          var path = Path()
          path.move(to: CGPoint(x: center.x + way.x * radius, y: center.y + way.y * radius))
          path.addLine(to: CGPoint(x: center.x + way.x * end, y: center.y + way.y * end))
          context.stroke(
            path, with: .color(color), style: StrokeStyle(lineWidth: width * unit, lineCap: .round))
        }
        for (day, minutes) in recap.days.enumerated() where day != best {
          let part = min(max((hand - Double(day)) / 24, 0), 1)
          line(day, 2 + 70 * (minutes / most).squareRoot() * part, .deep, 1.25)
        }
        line(best, 2 + 80 * moment.jump(2, 0.7), .white, 3)
      }
      VStack(spacing: 2) {
        Text("Biggest day").font(.body.weight(.medium))
        Text(recap.biggest.short).font(.title2.bold()).foregroundStyle(.white)
      }
      .scaleEffect(0.7 + 0.3 * moment.jump(2))
      .opacity(moment.at(2))
    }
    .frame(maxHeight: .infinity)
    .wide()
    Counting(value: recap.minutes, moment: moment, from: 0.2, text: written)
    Text("minutes of music. That is \(length) without stopping.").note().padding(.top, 6)
      .rise(moment, 1.2)
  }

  private var length: String {
    let hours = recap.minutes / 60
    let days = hours >= 24 ? count(hours / 24, "day") : nil
    let rest = hours % 24 > 0 ? count(hours % 24, "hour") : nil
    return [days, rest].compactMap(\.self).joined(separator: " and ")
  }
}

/// Behind the bars of the system too.
private struct StarPicture: View {
  let recap: Recap
  let moment: Moment

  var body: some View {
    let star = recap.artist
    FillingCover(
      id: star.picture ?? star.best.coverArt ?? recap.songs.first?.song.coverArt,
      icon: "person.fill",
      scale: 1.02 + 0.25 * (1 - moment.at(0, 1.6)) + min(moment.now, 60) * 0.008
    )
    .overlay {
      LinearGradient(
        stops: [
          .init(color: .black.opacity(0.6), location: 0), .init(color: .clear, location: 0.3),
          .init(color: .clear, location: 0.42), .init(color: .black.opacity(0.9), location: 1),
        ], startPoint: .top, endPoint: .bottom)
    }
    .ignoresSafeArea()
  }
}

private struct StarPage: View {
  let recap: Recap
  let moment: Moment

  var body: some View {
    let star = recap.artist
    Spacer()
    Text("Your artist of the year").note().rise(moment, 0.5)
    Huge(text: star.name, size: 104, width: moment.width, lines: 2).padding(.vertical, 8)
      .rise(moment, 0.8)
    Text(
      "\(count(star.plays, "play")) across \(count(star.songs, "song")). You came back \(star.days) days out of \(recap.days.count)."
    )
    .note().rise(moment, 1.3)
  }
}

private struct TopSongsPage: View {
  let recap: Recap
  let moment: Moment

  var body: some View {
    // From the fifth to the first, which takes the empty space above.
    ZStack(alignment: .bottomLeading) {
      Huge(text: "Your top songs", size: 60, width: moment.width, lines: 2)
        .padding(.bottom, 20)
        .opacity(moment.at(0.2) * (1 - moment.at(2, 0.4)))
      if let best = recap.songs.first {
        FillingCover(
          id: best.song.coverArt,
          scale: 1.3 - 0.28 * moment.at(2.1, 1.6) + min(moment.now, 60) * 0.006
        )
        .mask(alignment: .bottom) {
          Rectangle().scaleEffect(y: moment.at(2.1, 0.9), anchor: .bottom)
        }
        .wide()
      }
    }
    .frame(maxHeight: .infinity, alignment: .bottom)
    if let best = recap.songs.first {
      HStack(alignment: .bottom, spacing: 14) {
        VStack(alignment: .leading, spacing: 4) {
          Huge(text: best.song.title, size: 30, width: moment.width - 100, lines: 2)
          Text(best.song.subtitle).font(.body.weight(.medium)).foregroundStyle(faint).lineLimit(1)
        }
        VStack(alignment: .trailing, spacing: 0) {
          Text(written(best.plays)).font(.system(size: 38, weight: .bold))
          Text("plays").font(.body.weight(.medium)).foregroundStyle(faint)
        }
        .fixedSize()
      }
      .padding(.top, 14)
      .padding(.bottom, 12)
      .rise(moment, 2.5)
    }
    ForEach(Array(recap.songs.enumerated().dropFirst()), id: \.element.song.id) { place, one in
      HStack(spacing: 12) {
        Text("\(place + 1)").font(.body.weight(.semibold)).frame(width: 14)
        CoverView(id: one.song.coverArt, corner: 9).frame(width: 42, height: 42)
        VStack(alignment: .leading, spacing: 0) {
          Text(one.song.title).font(.body.weight(.semibold))
          Text(one.song.subtitle).font(.subheadline).foregroundStyle(faint)
        }
        Spacer(minLength: 0)
        Text(count(one.plays, "play")).font(.subheadline.monospacedDigit())
          .foregroundStyle(faint)
      }
      .lineLimit(1)
      .padding(.vertical, 6)
      .rise(moment, 0.4 + Double(4 - place) * 0.4)
    }
  }
}

private struct StreakPage: View {
  let streak: Recap.Streak
  let year: Int
  let moment: Moment

  var body: some View {
    Canvas { context, size in draw(context, size) }.padding(.vertical, 14)
    Counting(value: streak.days, moment: moment, from: 0.5, size: 78) { "\($0) days" }
    Text(
      "in a row with music. From \(streak.from.long) to \(streak.to.long), not one day off."
    )
    .note().padding(.top, 10).rise(moment, 1.4)
  }

  private func draw(_ context: GraphicsContext, _ size: CGSize) {
    let before = min(9, streak.from.sinceEpoch - Recap.first(year).sinceEpoch)
    let after = min(5, Recap.last(year).sinceEpoch - streak.to.sinceEpoch)
    let total = before + streak.days + after
    // However long it is, the dots light up in the same time.
    let each = 2 / Double(streak.days)
    var columns = 7
    func rows() -> Int { (total + columns - 1) / columns }
    while Double(rows()) * size.width / Double(columns) > size.height, columns < total {
      columns += 1
    }
    let cell = size.width / Double(columns)
    let top = (size.height - Double(rows()) * cell) / 2
    func dot(_ place: Int, _ radius: Double, _ opacity: Double) {
      let x = (Double(place % columns) + 0.5) * cell
      let y = top + (Double(place / columns) + 0.5) * cell
      context.fill(
        Path(
          ellipseIn: CGRect(x: x - radius, y: y - radius, width: 2 * radius, height: 2 * radius)),
        with: .color(.white.opacity(opacity)))
    }
    for place in 0..<total {
      dot(place, cell * 0.4, 0.18 * moment.at(0.2))
      let day = place - before
      guard (0..<streak.days).contains(day) else { continue }
      let part = moment.jump(0.5 + Double(day) * each, 0.45)
      // Once lit, a wave goes over them.
      let far = Double(place % columns + place / columns) * 1.2
      let wave = max(0, 1 - abs((moment.now - 3.4) * 26 - far) / 3)
      if part > 0 { dot(place, cell * 0.4 * part * (1 - 0.3 * wave), 1) }
    }
  }
}

private struct HoursPage: View {
  let hours: [Double]
  let moment: Moment

  var body: some View {
    let most = max(hours.max() ?? 1, 0.1)
    let best = hours.firstIndex(of: hours.max() ?? 0) ?? 0
    let quiet = hours.firstIndex(of: hours.min() ?? 0) ?? 0
    Huge(
      text: "You are \(kind(best)) listener", size: 50, width: moment.width, lines: 3
    )
    .padding(.top, 14).rise(moment, 0.3)
    Canvas { context, size in
      let gap = 3.0
      let width = (size.width - gap * 23) / 24
      for (hour, minutes) in hours.enumerated() {
        let part = minutes / most
        let swing = 1 + sin(moment.now * 2.2 + Double(hour) * 0.7)
        let sway = 1 - 0.03 * part * swing * moment.at(2, 1)
        let grown = min(moment.jump(0.6 + Double(hour) * 0.045, 0.8), 1.04)
        let height = max(3, size.height * part * grown * sway / 1.04)
        let bar = Path(
          roundedRect: CGRect(
            x: Double(hour) * (width + gap), y: size.height - height, width: width, height: height),
          cornerRadius: 4)
        let blue = Color(rgb: 0x8FA2FF)
        let color =
          hour == best
          ? blue.mix(with: .loom, by: moment.at(1.9)) : blue.opacity(0.25 + 0.6 * part)
        context.fill(bar, with: .color(color))
      }
    }
    .padding(.top, 28)
    HStack {
      ForEach(["00", "06", "12", "18", "23"], id: \.self) { hour in
        Text(hour).font(.subheadline.monospacedDigit()).foregroundStyle(faint)
        if hour != "23" { Spacer() }
      }
    }
    .padding(.top, 8)
    .accessibilityHidden(true)
    let peak = Text(clock(best)).bold().foregroundStyle(Color(rgb: 0xB4E882))
    let end = hours[quiet] < most * 0.1 ? ". At \(clock(quiet)), almost nothing." : "."
    Text("Your busiest hour is \(peak)\(end)").note().padding(.top, 24).rise(moment, 1.9)
  }

  private func kind(_ hour: Int) -> String {
    switch hour {
    case 5...11: "a morning"
    case 12...17: "an afternoon"
    case 18...21: "an evening"
    default: "a night"
    }
  }

  private func clock(_ hour: Int) -> String {
    "\((hour + 11) % 12 + 1)\u{A0}\(hour < 12 ? "am" : "pm")"
  }
}

private struct CrazePage: View {
  let craze: Recap.Craze
  let moment: Moment

  var body: some View {
    GeometryReader { space in
      let cards = min(craze.times, 8)
      let side = min(space.size.width, space.size.height) * 0.62
      ZStack {
        ForEach(0..<cards, id: \.self) { card in
          let part = moment.at(0.3 + Double(card) * 1.7 / Double(cards), 0.45)
          let step = Double(card) - Double(cards - 1) / 2
          let swing = sin(moment.now * 1.3 + Double(card) * 0.5) * 1.2 * moment.at(2.4, 1)
          CoverView(id: craze.song.coverArt, size: .large, corner: 16)
            .shadow(color: .black.opacity(0.3), radius: 8 * part, y: 4)
            .rotationEffect(.degrees((1 - part) * 14 + swing))
            .offset(x: step * side * 0.075, y: -step * side * 0.055 - (1 - part) * side * 1.6)
            .opacity(part > 0 ? 1 : 0)
        }
      }
      .frame(width: side, height: side)
      .position(x: space.size.width / 2, y: space.size.height / 2)
    }
    Counting(value: craze.times, moment: moment, from: 0.3, length: 1.9) { "\($0) times" }
    Text(
      "in a single day. On \(craze.on.long) you could not let go of \(Text(craze.song.title).bold())."
    )
    .note().lineLimit(4).padding(.top, 10).rise(moment, 1.6)
  }
}

private struct MonthsPage: View {
  let months: [Song?]
  let moment: Moment

  var body: some View {
    Huge(text: "Your year,\nmonth by month", size: 34, width: moment.width, lines: 2)
      .padding(.top, 8).padding(.bottom, 16).rise(moment, 0.2)
    Grid(horizontalSpacing: 10, verticalSpacing: 10) {
      ForEach(0..<4, id: \.self) { row in
        GridRow { ForEach(0..<3, id: \.self) { month(row * 3 + $0) } }
      }
    }
  }

  private func month(_ index: Int) -> some View {
    let song = months.indices.contains(index) ? months[index] : nil
    let part = moment.jump(0.4 + Double(index) * 0.13, 0.7)
    let name = Self.names[index]
    return VStack(alignment: .leading, spacing: 4) {
      ZStack {
        Color(rgb: 0xE2E2E6)
        if let song {
          FillingCover(id: song.coverArt)
        } else {
          Text(index == 11 ? "Now playing" : "–").font(.caption.weight(.semibold))
            .foregroundStyle(Color(rgb: 0x77777F))
        }
      }
      .clipShape(.rect(cornerRadius: 12))
      .rotation3DEffect(.degrees((1 - part) * -100), axis: (x: 0, y: 1, z: 0))
      .opacity(part > 0.1 ? 1 : 0)
      Text(song.map { "\(name) · \($0.title)" } ?? name).font(.caption.weight(.semibold))
        .lineLimit(1).opacity(moment.at(0.6 + Double(index) * 0.13))
    }
  }

  private static let names = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
  ]
}

private struct SharePage: View {
  let recap: Recap
  let moment: Moment
  let pictures: [String: UIImage]
  @Environment(Actions.self) private var actions
  @Environment(Playlists.self) private var playlists
  @State private var isBusy = false

  var body: some View {
    let isSaved = playlists.all?.contains { $0.name == recap.name } ?? false
    let part = moment.jump(0.2, 0.9)
    let swing = sin(moment.now * 0.9) * 5 * moment.at(1, 1) * (1 - moment.at(5, 2.5))
    RecapPoster(recap: recap, pictures: pictures)
      .frame(width: moment.width)
      .clipShape(.rect(cornerRadius: 22))
      .rotation3DEffect(.degrees(swing), axis: (x: 0, y: 1, z: 0))
      .rotationEffect(.degrees((1 - part) * 16))
      .offset(y: (1 - part) * 600)
      .frame(maxHeight: .infinity)
    HStack(spacing: 10) {
      ShareLink(
        item: RecapPicture(recap: recap, pictures: pictures), preview: SharePreview(recap.name)
      ) {
        label("Share")
      }
      .background(Color(rgb: 0xF5F5F7), in: .rect(cornerRadius: 14))
      .foregroundStyle(Color(rgb: 0x18181B))
      if !recap.playlist.isEmpty {
        Button(action: save) {
          label(isSaved ? "Playlist saved" : isBusy ? "Saving…" : "Save playlist")
        }
        .background(Color(rgb: 0x2C2C32), in: .rect(cornerRadius: 14))
        .disabled(isSaved || isBusy)
      }
    }
    .buttonStyle(.plain)
    .padding(.top, 16)
    .rise(moment, 0.9)
  }

  private func label(_ text: String) -> some View {
    Text(text).font(.body.weight(.semibold)).frame(maxWidth: .infinity, minHeight: 50)
      .contentShape(.rect)
  }

  private func save() {
    isBusy = true
    actions.attempt {
      defer { isBusy = false }
      try await playlists.create(recap.name, songs: recap.playlist)
    }
  }
}
