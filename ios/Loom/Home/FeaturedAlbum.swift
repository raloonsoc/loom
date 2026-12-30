import LoomCore
import SwiftUI

struct FeaturedAlbum: View {
  let album: Album
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback
  @Environment(\.dynamicTypeSize) private var type
  @State private var isBusy = false

  var body: some View {
    let layout =
      type.isAccessibilitySize
      ? AnyLayout(VStackLayout(alignment: .leading, spacing: 12))
      : AnyLayout(HStackLayout(spacing: 16))
    layout {
      NavigationLink(value: Page.album(album)) {
        CoverView(id: album.coverArt, size: .medium, corner: 14).frame(width: 148, height: 148)
      }
      .accessibilityHidden(true)
      VStack(alignment: .leading, spacing: 0) {
        NavigationLink(value: Page.album(album)) {
          VStack(alignment: .leading, spacing: 4) {
            Text("FEATURED TODAY").font(.caption.weight(.semibold)).foregroundStyle(Color.muted)
            Text(album.name).font(.title2.bold()).lineLimit(2)
            Text(facts).font(.subheadline).foregroundStyle(Color.muted).lineLimit(1)
          }
          .multilineTextAlignment(.leading)
          .contentShape(.rect)
        }
        HStack(spacing: 8) {
          Button {
            start { playback.play($0, source: album.name) }
          } label: {
            Label("Play", systemImage: "play.fill").fontWeight(.semibold).padding(.horizontal, 4)
          }
          .buttonStyle(.glassProminent)
          .foregroundStyle(Color.page)
          Button {
            start { playback.shuffle($0, source: album.name) }
          } label: {
            Label("Shuffle", systemImage: "shuffle").labelStyle(.iconOnly)
          }
          .buttonStyle(.glass)
          .buttonBorderShape(.circle)
        }
        .disabled(isBusy)
        .padding(.top, 12)
      }
    }
    .buttonStyle(.plain)
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(.horizontal, 20)
    .padding(.vertical, 4)
  }

  private var facts: String {
    [album.artist, album.year.flatMap { $0 > 0 ? String($0) : nil }].compactMap(\.self)
      .joined(separator: " · ")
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
