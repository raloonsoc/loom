import LoomCore
import SwiftUI

extension Playback {
  /// What to say instead of the artist while the connection is lost.
  var troubleText: LocalizedStringKey? {
    switch trouble {
    case .reconnecting: "Reconnecting…"
    case .offline: "Waiting for the connection"
    case nil: nil
    }
  }
}

struct PlayIcon: View {
  let size: CGFloat
  var color = Color.primary
  @Environment(Playback.self) private var playback
  @Environment(\.accessibilityReduceMotion) private var isStill
  /// Most songs start at once, and a spinner for a moment would only flicker.
  @State private var isSlow = false

  var body: some View {
    ZStack {
      if isSlow { ProgressView().controlSize(.regular).tint(color) }
      Icon(playback.isPlaying ? .pause : .play, fixed: isSlow ? size / 2 : size)
        .foregroundStyle(color)
        .id(playback.isPlaying)
        .transition(isStill ? .opacity : .scale(scale: 0.6).combined(with: .opacity))
    }
    .animation(.snappy(duration: 0.2), value: playback.isPlaying)
    .task(id: playback.isWaiting) {
      isSlow = false
      guard playback.isWaiting else { return }
      try? await Task.sleep(for: .milliseconds(400))
      isSlow = !Task.isCancelled
    }
  }
}

struct PlayerControls: View {
  var isSmall = false
  @Environment(Playback.self) private var playback
  @Environment(\.accent) private var accent

  var body: some View {
    HStack {
      mode(
        .shuffle, isOn: playback.queue.isShuffled,
        playback.queue.isShuffled ? "Turn shuffle off" : "Turn shuffle on",
        playback.toggleShuffle)
      Spacer(minLength: 0)
      button(.previous, "Previous", playback.previous)
      Spacer(minLength: 0)
      Button(action: playback.toggle) {
        PlayIcon(size: 32, color: .page)
          .frame(width: isSmall ? 56 : 68, height: isSmall ? 56 : 68)
          .background(Color.primary, in: .circle)
      }
      .accessibilityLabel(playback.isPlaying ? "Pause" : "Play")
      Spacer(minLength: 0)
      button(.next, "Next", playback.next)
      Spacer(minLength: 0)
      mode(
        .repeat, isOn: playback.queue.repeats != .off,
        badge: playback.queue.repeats == .one ? "1" : nil, repeatText, playback.cycleRepeat)
    }
    .buttonStyle(.plain)
    .sensoryFeedback(.selection, trigger: playback.queue.isShuffled)
    .sensoryFeedback(.selection, trigger: playback.queue.repeats)
    .padding(.horizontal, 16)
    .padding(.vertical, isSmall ? 4 : 10)
  }

  private var repeatText: LocalizedStringKey {
    switch playback.queue.repeats {
    case .off: "Repeat is off"
    case .all: "Repeating all"
    case .one: "Repeating this song"
    }
  }

  private func button(
    _ icon: ImageResource, _ label: LocalizedStringKey, _ act: @escaping () -> Void
  ) -> some View {
    Button(action: act) {
      Icon(icon, fixed: 30).frame(width: 56, height: 56)
        .contentShape(.rect)
    }
    .accessibilityLabel(label)
  }

  /// On is shown with a dot as well, not only by color.
  private func mode(
    _ icon: ImageResource, isOn: Bool, badge: String? = nil, _ label: LocalizedStringKey,
    _ act: @escaping () -> Void
  ) -> some View {
    Button(action: act) {
      Icon(icon, fixed: 23)
        .frame(width: 48, height: 48)
        .overlay(alignment: .topTrailing) {
          if let badge {
            Text(badge).font(.loom(fixed: 10, .semibold)).padding(.top, 7).padding(.trailing, 7)
          }
        }
        .overlay(alignment: .bottom) {
          if isOn { Circle().frame(width: 4, height: 4).padding(.bottom, 4) }
        }
        .foregroundStyle(isOn ? accent.mode : Color.soft)
        .contentShape(.rect)
    }
    .accessibilityLabel(label)
    .accessibilityAddTraits(isOn ? .isSelected : [])
  }
}

extension Color {
  /// Muted text over the colored background, where grey would be hard to read.
  static let soft = Color.primary.opacity(0.76)
}

/// A round button of glass. Its icon says what it does.
struct GlassCircle: ButtonStyle {
  var size: CGFloat = 44

  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .labelStyle(.iconOnly)
      .frame(width: size, height: size)
      .contentShape(.circle)
      .glassEffect(.regular.interactive(), in: .circle)
  }
}

extension TimeInterval {
  /// Like "3:05" or "1:02:03".
  var clock: String {
    let pattern = Duration.TimeFormatStyle.Pattern.self
    return Duration.seconds(max(self, 0).rounded(.down)).formatted(
      .time(
        pattern: self >= 3600
          ? pattern.hourMinuteSecond(padHourToLength: 1)
          : pattern.minuteSecond(padMinuteToLength: 1)))
  }
}

/// Of the file that is heard, when it is known.
private struct QualityMark: View {
  @Environment(Playback.self) private var playback

  var body: some View {
    let quality = playback.fileQuality
    ZStack {
      if let quality {
        Text(quality).font(.loom(.caption, .semibold)).foregroundStyle(Color.soft)
          .lineLimit(1)
          // Large text shrinks before it is cut.
          .minimumScaleFactor(0.5)
          .padding(.horizontal, 10)
          .padding(.vertical, 3)
          .background(Color.primary.opacity(0.08), in: .rect(cornerRadius: 9))
          .id(quality)
          .transition(.opacity)
      }
    }
    .animation(.easeInOut(duration: 0.2), value: quality)
  }
}

struct SeekBar: View {
  var showsQuality = false
  @Environment(Playback.self) private var playback
  @State private var dragged: Double?
  /// What each time takes, with and without hours.
  @ScaledMetric(relativeTo: .footnote) private var longTime = 62.0
  @ScaledMetric(relativeTo: .footnote) private var shortTime = 44.0

  var body: some View {
    // As tall as the bar, so the buttons do not move with a station.
    if playback.current?.isLive == true {
      Color.clear.frame(height: 50)
    } else {
      TimelineView(.animation(minimumInterval: 0.2, paused: !playback.isPlaying)) { _ in
        bar(total: playback.duration)
      }
      // Moves on a jump while paused, too.
      .id(playback.jumps)
      .padding(.horizontal, 24)
    }
  }

  private func bar(total: TimeInterval) -> some View {
    let part = dragged ?? playback.part ?? 0
    return VStack(spacing: 0) {
      GeometryReader { space in
        ZStack(alignment: .leading) {
          Capsule().fill(Color.primary.opacity(0.15))
          Capsule().fill(Color.primary).frame(width: max(space.size.width * part, 0))
        }
        .frame(height: dragged == nil ? 4 : 8)
        .frame(maxHeight: .infinity)
        .contentShape(.rect)
        .gesture(
          DragGesture(minimumDistance: 0)
            .onChanged { dragged = min(max($0.location.x / space.size.width, 0), 1) }
            .onEnded { _ in
              if let dragged { playback.seek(to: dragged * total) }
              dragged = nil
            })
      }
      .frame(height: 32)
      .animation(.easeOut(duration: 0.15), value: dragged == nil)
      HStack {
        Text((part * total).clock)
        Spacer()
        Text("-" + (total - (part * total).rounded(.down)).clock)
      }
      .font(Self.timeFont)
      .foregroundStyle(Color.soft)
    }
    .accessibilityElement()
    .accessibilityLabel("Position")
    .accessibilityValue("\((part * total).clock) of \(total.clock)")
    .accessibilityAdjustableAction { direction in
      playback.seek(to: playback.position + (direction == .increment ? 10 : -10))
    }
    .overlay(alignment: .bottom) {
      if showsQuality { quality(total) }
    }
  }

  /// Between the two times. It takes no room of its own, so nothing moves when it comes or goes.
  private func quality(_ total: TimeInterval) -> some View {
    Text(verbatim: "0:00").font(Self.timeFont).hidden()
      .frame(maxWidth: .infinity)
      .overlay {
        QualityMark().fixedSize(horizontal: false, vertical: true)
          .padding(.horizontal, total >= 3600 ? longTime : shortTime)
      }
  }

  private static let timeFont = Font.loom(.footnote, .medium).monospacedDigit()
}
