import LoomCore
import SwiftUI

struct PlayerView: View {
  enum Page { case cover, lyrics, queue }

  @Environment(Playback.self) private var playback
  @Environment(Library.self) private var library
  @Environment(Actions.self) private var actions
  @Environment(\.dismiss) private var dismiss
  @State private var page = Page.cover

  var body: some View {
    ZStack {
      Backdrop(cover: playback.current?.coverArt, isMoving: playback.isPlaying)
      if let song = playback.current {
        Group {
          if page == .cover { coverPage(song) } else { panel(song) }
        }
        .transition(.opacity)
      }
    }
    .animation(.easeInOut(duration: 0.2), value: page)
    .messages()
    .questions()
    .dynamicTypeSize(...DynamicTypeSize.accessibility2)
    .onChange(of: playback.current == nil) { if playback.current == nil { dismiss() } }
  }

  private var close: some View {
    Button {
      dismiss()
    } label: {
      Icon(.arrowDown01, fixed: 24)
    }
    .buttonStyle(GlassCircle())
    .accessibilityLabel("Close player")
  }

  // MARK: - The cover

  private func coverPage(_ song: Song) -> some View {
    VStack(spacing: 0) {
      ZStack {
        HStack {
          close
          Spacer()
          if !song.isLive {
            MoreButton(label: "More options", color: .primary, size: 44) { SongMenu(song: song) }
              .menuStyle(.button)
              .buttonStyle(GlassCircle())
          }
        }
        if let source = playback.queue.source {
          VStack(spacing: 0) {
            Text("Playing from").font(.loom(.caption)).foregroundStyle(Color.soft)
            Text(source).font(.loom(.subheadline, .semibold))
          }
          .lineLimit(1)
          .padding(.horizontal, 56)
        }
      }
      .frame(minHeight: 48)
      .padding(.horizontal, 20)
      Spacer(minLength: 8)
      CoverView(id: song.coverArt, size: .large, corner: 34, icon: song.icon)
        .shadow(color: .black.opacity(0.25), radius: 20, y: 10)
        .scaleEffect(playback.isPlaying ? 1 : 0.94)
        .animation(.easeInOut(duration: 0.35), value: playback.isPlaying)
        .padding(.horizontal, 24)
      Spacer(minLength: 8)
      title(song)
      SeekBar(showsQuality: true).padding(.bottom, 8)
      PlayerControls()
      Spacer(minLength: 0).frame(maxHeight: 40)
      HStack(spacing: 8) {
        if song.isMusic { pill("Lyrics", .mic01, .lyrics) }
        pill("Up next", .queue01, .queue)
      }
      .padding(.horizontal, 20)
      .padding(.vertical, 10)
    }
  }

  private func title(_ song: Song) -> some View {
    HStack(spacing: 12) {
      VStack(alignment: .leading, spacing: 2) {
        MarqueeText(song.title).font(.loom(27, relativeTo: .title2, .bold)).tracking(-0.7)
          .accessibilityAddTraits(.isHeader)
        Group {
          if let trouble = playback.troubleText {
            Text(trouble).foregroundStyle(Color.primary)
          } else {
            MarqueeText(subtitle(song)).foregroundStyle(Color.soft)
          }
        }
        .font(.loom(.body))
      }
      .lineLimit(1)
      .frame(maxWidth: .infinity, alignment: .leading)
      if song.isMusic { star(song, size: 48) }
    }
    .padding(.horizontal, 24)
    .padding(.vertical, 8)
  }

  private func star(_ song: Song, size: CGFloat) -> some View {
    StarButton(isOn: library.starred.contains(song.id)) { actions.toggleStar(song) }
      .buttonStyle(GlassCircle(size: size))
  }

  private func subtitle(_ song: Song) -> String {
    var parts = [song.subtitle]
    if let album = song.album, album != song.subtitle { parts.append(album) }
    return parts.filter { !$0.isEmpty }.joined(separator: " · ")
  }

  private func pill(_ text: LocalizedStringKey, _ icon: ImageResource, _ page: Page) -> some View {
    Button {
      self.page = page
    } label: {
      Label(text, icon: icon).font(.loom(.subheadline, .semibold))
        .frame(maxWidth: .infinity, minHeight: 48)
        .background(Color.primary.opacity(0.08), in: .rect(cornerRadius: 12))
        .contentShape(.rect)
    }
    .buttonStyle(.plain)
  }

  // MARK: - The lyrics and the queue

  private func panel(_ song: Song) -> some View {
    VStack(spacing: 4) {
      HStack(spacing: 12) {
        Button {
          page = .cover
        } label: {
          HStack(spacing: 12) {
            CoverView(id: song.coverArt, corner: 14, icon: song.icon).frame(width: 46, height: 46)
            VStack(alignment: .leading, spacing: 0) {
              MarqueeText(song.title).font(.loom(.headline, .semibold))
              MarqueeText(song.subtitle).font(.loom(14, relativeTo: .subheadline))
                .foregroundStyle(Color.soft)
            }
            .lineLimit(1)
            Spacer(minLength: 0)
          }
          .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint("Shows the cover")
        if song.isMusic { star(song, size: 44) }
        close
      }
      .frame(minHeight: 48)
      .padding(.horizontal, 20)
      if song.isMusic { PageSwitch(page: $page).padding(.horizontal, 20).padding(.vertical, 8) }
      Group {
        if page == .lyrics, song.isMusic { LyricsView(song: song).id(song.id) } else { QueueView() }
      }
      .frame(maxHeight: .infinity)
      SeekBar()
      PlayerControls(isSmall: true).padding(.bottom, 12)
    }
  }
}

/// Goes from the lyrics to the queue and back.
private struct PageSwitch: View {
  @Binding var page: PlayerView.Page
  @Namespace private var space

  var body: some View {
    HStack(spacing: 0) {
      option("Lyrics", .lyrics)
      option("Up next", .queue)
    }
    .padding(4)
    .glassEffect(.regular.interactive(), in: .capsule)
    .sensoryFeedback(.selection, trigger: page)
    .accessibilityElement(children: .contain)
    .accessibilityLabel("Page")
  }

  private func option(_ text: LocalizedStringKey, _ option: PlayerView.Page) -> some View {
    Button {
      page = option
    } label: {
      Text(text).font(.loom(.subheadline, .semibold)).lineLimit(1)
        .frame(maxWidth: .infinity, minHeight: 40)
        .background {
          if page == option {
            Capsule().fill(Color.primary.opacity(0.14))
              .matchedGeometryEffect(id: "chosen", in: space)
          }
        }
        .contentShape(.capsule)
    }
    .buttonStyle(.plain)
    .accessibilityAddTraits(page == option ? .isSelected : [])
  }
}
