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
            CoverView(id: song.coverArt, corner: 6, icon: song.icon).frame(width: 32, height: 32)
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
          PlayIcon(size: 22).frame(width: 44, height: 44).contentShape(.rect)
        }
        .accessibilityLabel(playback.isPlaying ? "Pause" : "Play")
        if placement != .inline {
          Button(action: playback.next) {
            Icon(.next, fixed: 22)
              .frame(width: 44, height: 44).contentShape(.rect)
          }
          .accessibilityLabel("Next")
        }
      }
      .buttonStyle(.plain)
      .padding(.leading, 12)
      .padding(.trailing, 6)
      .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    } else {
      Text("Nothing is playing").font(.loom(.subheadline)).foregroundStyle(Color.muted)
    }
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
