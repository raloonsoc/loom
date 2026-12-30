import LoomCore
import SwiftUI

/// What plays, over the tabs of every page.
struct MiniPlayer: View {
  /// The full player is over it.
  let isCovered: Bool
  let open: () -> Void
  @Environment(Playback.self) private var playback
  @Environment(\.accent) private var accent
  @Environment(\.tabViewBottomAccessoryPlacement) private var placement

  var body: some View {
    if let song = playback.current {
      HStack(spacing: 4) {
        Button(action: open) {
          HStack(spacing: 10) {
            CoverView(id: song.coverArt, corner: 11, icon: song.icon).frame(width: 36, height: 36)
            VStack(alignment: .leading, spacing: 0) {
              MarqueeText(song.title, isHidden: isCovered).font(.loom(.subheadline, .semibold))
              Group {
                if let trouble = playback.troubleText {
                  Text(trouble).foregroundStyle(accent.color)
                } else {
                  Text(song.subtitle).foregroundStyle(Color.muted)
                }
              }
              .font(.loom(.caption))
            }
            .lineLimit(1)
            Spacer(minLength: 0)
          }
          .contentShape(.rect)
        }
        .accessibilityHint("Opens the player")
        Button(action: playback.toggle) {
          PlayIcon(size: 15, color: .page)
            .frame(width: 30, height: 30)
            .background(Color.primary, in: .circle)
            .overlay { PlayedRing(isStill: isCovered).padding(-4) }
            .frame(width: 44, height: 44)
            .contentShape(.rect)
        }
        .accessibilityLabel(playback.isPlaying ? "Pause" : "Play")
        if placement != .inline {
          Button(action: playback.next) {
            Icon(.next, fixed: 20)
              .frame(width: 44, height: 44).contentShape(.rect)
          }
          .accessibilityLabel("Next")
        }
      }
      .buttonStyle(.plain)
      .padding(.leading, 8)
      .padding(.trailing, 6)
      .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    } else {
      Text("Nothing is playing").font(.loom(.subheadline)).foregroundStyle(Color.muted)
    }
  }
}

/// How much of the song has played. A station has none.
private struct PlayedRing: View {
  let isStill: Bool
  @Environment(Playback.self) private var playback

  var body: some View {
    TimelineView(.animation(minimumInterval: 1, paused: isStill || !playback.isPlaying)) { _ in
      if let part = playback.part {
        ZStack {
          Circle().stroke(Color.primary.opacity(0.24), lineWidth: 2)
          Circle().trim(from: 0, to: part)
            .stroke(Color.primary, style: StrokeStyle(lineWidth: 2, lineCap: .round))
            .rotationEffect(.degrees(-90))
        }
        .padding(1)
      }
    }
    // Moves on a jump while paused, too.
    .id(playback.jumps)
    .accessibilityHidden(true)
  }
}

extension View {
  /// Hidden while there is nothing to play, where iOS can hide it.
  @ViewBuilder func miniPlayer(isShown: Bool, _ player: () -> some View) -> some View {
    if #available(iOS 26.1, *) {
      tabViewBottomAccessory(isEnabled: isShown, content: player)
    } else {
      tabViewBottomAccessory(content: player)
    }
  }
}
