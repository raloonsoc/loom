import LoomCore
import SwiftUI

/// A picture of the app.
struct Picture: View {
  let resource: ImageResource
  let corner: CGFloat

  init(_ resource: ImageResource, corner: CGFloat) {
    self.resource = resource
    self.corner = corner
  }

  var body: some View {
    Image(resource).resizable().scaledToFit().clipShape(.rect(cornerRadius: corner))
      .accessibilityHidden(true)
  }
}

struct MixCover: View {
  let mix: Mix
  var size = Covers.Size.medium
  let corner: CGFloat

  var body: some View {
    switch mix.light {
    case .picture(let picture): Picture(picture, corner: corner)
    case .covers(let covers):
      CoverView(id: covers.first, size: size, corner: corner)
        .overlay(alignment: .bottomLeading) {
          Text(mix.name).font(.loom(.caption, .semibold)).foregroundStyle(.white)
            .padding(.horizontal, 9).padding(.vertical, 4)
            .background(color, in: .rect(cornerRadius: 8))
            .padding(8)
            .accessibilityHidden(true)
        }
    }
  }

  private var color: Color {
    let number = Int(mix.name.filter(\.isNumber)) ?? 1
    return Self.colors[max(number - 1, 0) % Self.colors.count]
  }

  private static let colors = [
    Color(rgb: 0xC2410C), Color(rgb: 0x1D4ED8), Color(rgb: 0x6D28D9), Color(rgb: 0x0F766E),
  ]
}

extension Mix {
  var light: ColorSource {
    switch id {
    case Mix.onRepeat: .picture(.mixRepeat)
    case Mix.forgotten: .picture(.mixForgotten)
    default: .cover(cover)
    }
  }
}

/// A square picture with two lines under it, that opens a page.
struct Tile<Cover: View>: View {
  let title: String
  var note: String?
  let page: Page
  /// Nil to be as wide as its place.
  var width: CGFloat? = 150
  @ViewBuilder let cover: Cover

  var body: some View {
    NavigationLink(value: page) {
      VStack(alignment: .leading, spacing: 1) {
        cover.aspectRatio(1, contentMode: .fit).padding(.bottom, 7)
        Text(title).font(.loom(.subheadline, .semibold))
        if let note { Text(note).font(.loom(.footnote)).foregroundStyle(Color.muted) }
      }
      .lineLimit(1)
      .frame(width: width, alignment: .leading)
      .frame(maxWidth: width ?? .infinity, alignment: .leading)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
  }
}

struct AlbumTile: View {
  let album: Album
  var note: String?
  var width: CGFloat? = 150
  /// Some song of it plays.
  var isPlaying = false

  var body: some View {
    Tile(
      title: album.name, note: note ?? album.artist ?? "", page: .album(album), width: width
    ) {
      CoverView(id: album.coverArt, size: .medium, corner: 18, icon: .disc3)
        .overlay(alignment: .bottomTrailing) {
          if isPlaying {
            PlayingMark(color: .primary).frame(width: 34, height: 34)
              .glassEffect(.regular, in: .circle)
              .padding(8)
          }
        }
    }
    .contextMenu { AlbumMenu(album: album) }
  }
}

/// Tiles in a line, under their heading.
struct TileRow<Tiles: View>: View {
  let title: String
  /// Where the rest of them is.
  var all: Page?
  @ViewBuilder let tiles: Tiles

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Heading(title: title, all: all)
      ScrollView(.horizontal) {
        LazyHStack(alignment: .top, spacing: 14) { tiles }
      }
      .contentMargins(.horizontal, 20, for: .scrollContent)
      .scrollIndicators(.hidden)
    }
  }
}

struct Heading: View {
  let title: String
  var all: Page?
  /// When the rest of them is not another page.
  var showAll: (() -> Void)?

  var body: some View {
    HStack {
      Text(title).font(.loom(.title3, .bold)).accessibilityAddTraits(.isHeader)
      Spacer()
      Group {
        if let all {
          NavigationLink("See all", value: all)
        } else if let showAll {
          Button("See all", action: showAll).buttonStyle(.plain)
        }
      }
      .font(.loom(.subheadline)).foregroundStyle(Color.muted)
      .accessibilityLabel("See all of \(title)")
    }
    .frame(minHeight: 44)
    .padding(.horizontal, 20)
    .padding(.top, 18)
  }
}
