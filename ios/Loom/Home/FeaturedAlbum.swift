import LoomCore
import SwiftUI

/// The album of the day: its cover, with the title and the buttons on a panel over it.
struct FeaturedAlbum: View {
  let album: Album
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback
  @Environment(Covers.self) private var covers
  @Environment(\.dynamicTypeSize) private var type
  @State private var isBusy = false
  @State private var tone: RGB?

  var body: some View {
    panel
      .padding(10)
      .padding(.top, 110)
      .frame(maxWidth: .infinity, minHeight: 270, alignment: .bottom)
      .background {
        NavigationLink(value: Page.album(album)) {
          // Only the middle of the cover fits.
          Color.clear
            .overlay {
              CoverView(id: album.coverArt, size: .large, corner: 0, icon: .disc3, iconScale: 0.2)
                .scaledToFill()
            }
            .clipped()
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHidden(true)
      }
      .clipShape(.rect(cornerRadius: 34))
      .shadow(color: .black.opacity(0.25), radius: 18, y: 10)
      .padding(.horizontal, 20)
      .task(id: album.coverArt) {
        guard let cover = album.coverArt else { return }
        tone = await covers.colors(cover)?.all[0]
      }
  }

  private var panel: some View {
    // The buttons go under the title when they would leave it no space.
    let layout =
      type >= .xxLarge
      ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12))
      : AnyLayout(HStackLayout(spacing: 8))
    return layout {
      NavigationLink(value: Page.album(album)) {
        VStack(alignment: .leading, spacing: 0) {
          Text("Featured today").font(.loom(.footnote, .medium)).foregroundStyle(Color.onCover)
          Text(album.name).font(.loom(.title2, .bold)).foregroundStyle(Color.paper).lineLimit(2)
          Text(facts).font(.loom(.footnote)).foregroundStyle(Color.onCover).lineLimit(1)
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      buttons
    }
    .padding(.leading, 18)
    .padding([.vertical, .trailing], 12)
    .glassEffect(
      .regular.tint((tone ?? Ground.dark.surface).panel.color.opacity(0.6)),
      in: .rect(cornerRadius: 26)
    )
    // White on dark glass on both themes, like the picture it is on.
    .environment(\.colorScheme, .dark)
  }

  private var buttons: some View {
    HStack(spacing: 8) {
      Button {
        start { playback.shuffle($0, source: album.name) }
      } label: {
        Icon(.shuffle, fixed: 21).foregroundStyle(Color.paper).frame(width: 48, height: 48)
          .background(Color.paper.opacity(0.17), in: .circle)
          .contentShape(.circle)
      }
      .accessibilityLabel("Shuffle \(album.name)")
      Button {
        start { playback.play($0, source: album.name) }
      } label: {
        HStack(spacing: 8) {
          Icon(.play, fixed: 17)
          Text("Play").font(.loom(.callout, .semibold))
        }
        .fixedSize()
        .foregroundStyle(Color.page)
        .padding(.leading, 16)
        .padding(.trailing, 20)
        .frame(minHeight: 48)
        .background(Color.paper, in: .capsule)
        .contentShape(.capsule)
      }
      .accessibilityLabel("Play \(album.name)")
    }
    .buttonStyle(PanelButton())
    .disabled(isBusy)
  }

  private var facts: String {
    [album.artist, album.yearText].compactMap(\.self).joined(separator: " · ")
  }

  private func start(_ play: @escaping ([Song]) -> Void) {
    isBusy = true
    Task {
      defer { isBusy = false }
      do {
        play(try await library.album(album).songs)
      } catch { playback.problem = error.friendly }
    }
  }
}

private struct PanelButton: ButtonStyle {
  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .opacity(configuration.isPressed ? 0.7 : 1)
      .scaleEffect(configuration.isPressed ? 0.96 : 1)
      .animation(.snappy(duration: 0.2), value: configuration.isPressed)
  }
}

extension Color {
  /// Not the primary color, which glass mixes with what is behind.
  fileprivate static let paper = Color(rgb: 0xF5F5F7)
  fileprivate static let onCover = paper.opacity(0.86)
}
