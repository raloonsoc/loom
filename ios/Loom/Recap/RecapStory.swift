import LoomCore
import SwiftUI

/// The summary of the year, page after page. A tap turns the page, holding a finger stops it, and pulling
/// it down closes it.
struct RecapStory: View {
  let recap: Recap
  private let pages: [RecapPage]
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @Environment(\.dismiss) private var dismiss
  @Environment(\.scenePhase) private var phase
  @Environment(\.accessibilityReduceMotion) private var wantsCalm
  @Environment(\.accessibilityVoiceOverEnabled) private var isSpoken
  @State private var shown = Shown(index: 0, from: UnitPoint(x: 0.5, y: 0.3))
  /// The one before, until this one covers it.
  @State private var below: Shown?
  /// Nothing moves anymore.
  @State private var isOver = false
  @State private var pull: CGFloat = 0
  @State private var pressedAt: Date?
  @GestureState private var isHeld = false
  @State private var taster: Taster?
  @State private var pictures: [String: UIImage] = [:]

  private struct Shown {
    let index: Int
    /// Where it grows from.
    let from: UnitPoint
    var clock = Clock()
  }

  init(recap: Recap) {
    self.recap = recap
    pages = RecapPage.all(of: recap)
  }

  /// Pages are complete from the start and wait.
  private var isStill: Bool { wantsCalm || isSpoken }
  private var isRunning: Bool { !isHeld && phase == .active }
  private var page: RecapPage { pages[shown.index] }

  var body: some View {
    GeometryReader { space in
      TimelineView(.animation(minimumInterval: 1 / 60, paused: !isRunning || isOver || isStill)) {
        stage(at: $0.date, width: space.size.width - 2 * Self.margin)
      }
      .contentShape(.rect)
      .gesture(press(in: space.size.width))
    }
    .offset(y: pull)
    .presentationBackground(.clear)
    .messages()
    .dynamicTypeSize(...DynamicTypeSize.xLarge)
    .preferredColorScheme(page.isPale ? .light : .dark)
    .accessibilityAction(named: "Next") { go(to: shown.index + 1) }
    .accessibilityAction(named: "Previous") { go(to: shown.index - 1) }
    .accessibilityAction(.escape) { dismiss() }
    .onChange(of: isRunning) {
      shown.clock.run(isRunning)
      if phase == .active { taster?.resume() } else { taster?.pause() }
    }
    .onChange(of: shown.index, initial: true) { taste() }
    .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
    .onDisappear {
      UIApplication.shared.isIdleTimerDisabled = false
      taster?.close()
    }
    .task {
      for cover in RecapPoster.covers(of: recap) {
        pictures[cover] = await covers.image(cover, .medium)
      }
    }
  }

  private func stage(at date: Date, width: CGFloat) -> some View {
    let now = isStill ? Moment.done : shown.clock.seconds(at: date)
    let moment = Moment(now: now, width: width)
    return ZStack(alignment: .top) {
      if let below, now < Self.reveal {
        view(of: pages[below.index], Moment(now: below.clock.seconds(at: date), width: width))
      }
      view(of: page, moment)
        .clipShape(Growing(part: moment.at(0, Self.reveal), from: shown.from))
      bars(now).padding(.horizontal, Self.margin).padding(.top, 10)
    }
    .onChange(of: !isStill && now >= page.seconds) { _, isDone in if isDone { end() } }
  }

  private func view(of page: RecapPage, _ moment: Moment) -> some View {
    ZStack {
      page.back.ignoresSafeArea()
      RecapPageView(page: page, recap: recap, moment: moment, pictures: pictures)
        .foregroundStyle(page.ink)
    }
  }

  private func bars(_ now: TimeInterval) -> some View {
    VStack(spacing: 0) {
      HStack(spacing: 4) {
        ForEach(pages.indices, id: \.self) { index in
          let part =
            index == shown.index
            ? min(max(now / page.seconds, 0), 1) : index < shown.index ? 1 : 0
          Capsule().fill(page.ink.opacity(0.3))
            .overlay(alignment: .leading) {
              GeometryReader { space in
                Capsule().fill(page.ink).frame(width: space.size.width * part)
              }
            }
            .frame(height: 3)
        }
      }
      .accessibilityHidden(true)
      HStack {
        Text(recap.name).font(.body.weight(.semibold))
        Spacer()
        Button("Close", systemImage: "xmark") { dismiss() }
          .labelStyle(.iconOnly).font(.title3.weight(.semibold))
          .frame(width: 48, height: 48).contentShape(.rect)
          .padding(.trailing, -14)
      }
      .buttonStyle(.plain)
    }
    .foregroundStyle(page.ink)
  }

  private func press(in width: CGFloat) -> some Gesture {
    DragGesture(minimumDistance: 0)
      .updating($isHeld) { _, isHeld, _ in isHeld = true }
      .onChanged {
        if pressedAt == nil { pressedAt = $0.time }
        pull = Self.isMove($0.translation) || pull > 0 ? max($0.translation.height, 0) : 0
      }
      .onEnded {
        let length = $0.time.timeIntervalSince(pressedAt ?? $0.time)
        pressedAt = nil
        if $0.translation.height > Self.farEnough { return dismiss() }
        withAnimation(.spring) { pull = 0 }
        if !Self.isMove($0.translation), length < Self.longestTap {
          go(to: shown.index + ($0.startLocation.x < width * 0.3 ? -1 : 1))
        }
      }
  }

  private static func isMove(_ size: CGSize) -> Bool { hypot(size.width, size.height) > 10 }

  private func end() {
    if shown.index == pages.count - 1 { isOver = true } else { go(to: shown.index + 1) }
  }

  private func go(to index: Int) {
    guard pages.indices.contains(index) else { return }
    var old = shown
    old.clock.run(false)
    below = old
    isOver = false
    shown = Shown(index: index, from: UnitPoint(x: index > old.index ? 1 : 0, y: 0.75))
  }

  private func taste() {
    if taster == nil { taster = Taster(playback) }
    if let song = page.song(of: recap), !song.isGone { taster?.play(song) }
  }

  static let margin: CGFloat = 22
  private static let reveal: TimeInterval = 0.6
  private static let farEnough: CGFloat = 110
  private static let longestTap: TimeInterval = 0.35
}

/// A circle that ends up covering everything.
private nonisolated struct Growing: Shape {
  let part: Double
  let from: UnitPoint

  func path(in box: CGRect) -> Path {
    // Also what is under the bars of the system.
    let all = box.insetBy(dx: -200, dy: -200)
    if part >= 1 { return Path(all) }
    let center = CGPoint(x: box.width * from.x, y: box.height * from.y)
    let radius = hypot(all.width, all.height) * part
    return Path(
      ellipseIn: CGRect(
        x: center.x - radius, y: center.y - radius, width: 2 * radius, height: 2 * radius))
  }
}
