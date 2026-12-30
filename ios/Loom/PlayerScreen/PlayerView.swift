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
      Image(systemName: "chevron.down").font(.system(size: 18, weight: .semibold))
        .frame(width: 48, height: 48).contentShape(.rect)
    }
    .buttonStyle(.plain)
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
            MoreButton(label: "More options", color: .primary, size: 48) { SongMenu(song: song) }
          }
        }
        if let source = playback.queue.source {
          VStack(spacing: 0) {
            Text("Playing from").font(.caption).foregroundStyle(Color.soft)
            Text(source).font(.subheadline.weight(.semibold))
          }
          .lineLimit(1)
          .padding(.horizontal, 56)
        }
      }
      .padding(.horizontal, 8)
      Spacer(minLength: 8)
      CoverView(id: song.coverArt, size: .large, corner: 20, icon: song.icon)
        .shadow(color: .black.opacity(0.25), radius: 20, y: 10)
        .scaleEffect(playback.isPlaying ? 1 : 0.94)
        .animation(.easeInOut(duration: 0.35), value: playback.isPlaying)
        .padding(.horizontal, 24)
      Spacer(minLength: 8)
      title(song)
      SeekBar()
      PlayerControls()
      Spacer(minLength: 0).frame(maxHeight: 40)
      HStack(spacing: 8) {
        if song.isMusic { pill("Lyrics", "quote.bubble", .lyrics) }
        pill("Up next", "list.bullet", .queue)
      }
      .padding(.horizontal, 20)
      .padding(.vertical, 10)
    }
  }

  private func title(_ song: Song) -> some View {
    HStack(spacing: 8) {
      VStack(alignment: .leading, spacing: 2) {
        MarqueeText(song.title).font(.title2.bold()).accessibilityAddTraits(.isHeader)
        Group {
          if let trouble = playback.troubleText {
            Text(trouble).foregroundStyle(Color.primary)
          } else {
            MarqueeText(subtitle(song)).foregroundStyle(Color.soft)
          }
        }
        .font(.body)
      }
      .lineLimit(1)
      .frame(maxWidth: .infinity, alignment: .leading)
      if song.isMusic { star(song).font(.title2) }
    }
    .padding(.leading, 24)
    .padding(.trailing, song.isMusic ? 14 : 24)
    .padding(.vertical, 8)
  }

  private func star(_ song: Song) -> some View {
    StarButton(isOn: library.starred.contains(song.id)) { actions.toggleStar(song) }
      .labelStyle(.iconOnly)
      .buttonStyle(.plain)
      .frame(width: 44, height: 48)
      .contentShape(.rect)
  }

  private func subtitle(_ song: Song) -> String {
    var parts = [song.subtitle]
    if let album = song.album, album != song.subtitle { parts.append(album) }
    return parts.filter { !$0.isEmpty }.joined(separator: " · ")
  }

  private func pill(_ text: LocalizedStringKey, _ icon: String, _ page: Page) -> some View {
    Button {
      self.page = page
    } label: {
      Label(text, systemImage: icon).font(.subheadline.weight(.semibold))
        .frame(maxWidth: .infinity, minHeight: 48)
        .background(Color.primary.opacity(0.08), in: .rect(cornerRadius: 12))
        .contentShape(.rect)
    }
    .buttonStyle(.plain)
  }

  // MARK: - The lyrics and the queue

  private func panel(_ song: Song) -> some View {
    VStack(spacing: 4) {
      HStack(spacing: 0) {
        close
        Button {
          page = .cover
        } label: {
          HStack(spacing: 12) {
            CoverView(id: song.coverArt, corner: 6, icon: song.icon).frame(width: 40, height: 40)
            VStack(alignment: .leading, spacing: 0) {
              MarqueeText(song.title).font(.subheadline.weight(.semibold))
              MarqueeText(song.subtitle).font(.caption).foregroundStyle(Color.soft)
            }
            .lineLimit(1)
            Spacer(minLength: 0)
          }
          .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint("Shows the cover")
        if song.isMusic { star(song).font(.title3) }
      }
      .padding(.horizontal, 8)
      if song.isMusic {
        Picker("Page", selection: $page) {
          Text("Lyrics").tag(Page.lyrics)
          Text("Up next").tag(Page.queue)
        }
        .pickerStyle(.segmented)
        .padding(.horizontal, 20)
        .padding(.vertical, 4)
      }
      Group {
        if page == .lyrics, song.isMusic { LyricsView(song: song).id(song.id) } else { QueueView() }
      }
      .frame(maxHeight: .infinity)
      SeekBar()
      PlayerControls(isSmall: true).padding(.bottom, 12)
    }
  }
}
