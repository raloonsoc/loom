import LoomCore
import SwiftUI

struct ArtistScreen: View {
  /// As it came in a list, without its albums.
  let artist: Artist
  @Environment(Library.self) private var library

  var body: some View {
    Loader {
      try await library.openArtist(artist.id, show: $0)
    } page: { whole, gap in
      ArtistPage(artist: whole ?? artist, isWhole: whole != nil, gap: gap)
    }
  }
}

/// The page takes the tone of the picture.
private struct ArtistPage: View {
  let artist: Artist
  let isWhole: Bool
  let gap: Gap?
  @Environment(Library.self) private var library
  @Environment(Playback.self) private var playback
  @Environment(Actions.self) private var actions
  @Environment(Covers.self) private var covers
  @State private var top: [Song] = []
  @State private var info = ArtistInfo()
  @State private var tint = Tint(nil)

  var body: some View {
    let releases = artist.newestFirst
    ScrollView {
      VStack(alignment: .leading, spacing: 0) {
        head
        if let gap { GapView(gap: gap) }
        if !top.isEmpty { topSongs }
        albums(releases.filter { !$0.isShort })
        short(releases.filter(\.isShort))
        if !info.similar.isEmpty {
          TileRow(title: "Similar artists") {
            ForEach(info.similar) { ArtistTile(artist: $0) }
          }
        }
        if let text = info.text { About(text: text) }
      }
      .padding(.bottom, 20)
    }
    .ignoresSafeArea(edges: .top)
    .scrollEdgeEffectStyle(.soft, for: .top)
    .background(tint.page)
    .barTitle(artist.name, after: HeadSize.titleEnd)
    .toolbar {
      StarButton(isOn: library.starred.contains(artist.id)) { actions.toggleStar(artist) }
    }
    .environment(\.accent, tint.accent)
    // Without them, the page is still complete.
    .task { try? await library.openTopSongs(of: artist) { top = $0 } }
    .task { try? await library.openArtistInfo(artist.id) { info = $0 } }
    .task(id: artist.picture) {
      guard let picture = artist.picture, let colors = await covers.colors(picture) else { return }
      withAnimation(.easeInOut(duration: 0.4)) { tint = Tint(colors) }
    }
  }

  private var head: some View {
    PictureHead(title: artist.name, picture: artist.picture, icon: .user02, page: tint.page) {
      // Its line is there from the start, so that nothing moves.
      Text(isWhole ? artist.releases : " ")
    } buttons: {
      PlayPair(other: "Start mix") {
        if top.isEmpty {
          actions.play(artist)
        } else {
          playback.play(top, source: artist.name)
        }
      } start: {
        actions.startMix(of: artist)
      }
    }
  }

  @ViewBuilder private var topSongs: some View {
    Heading(title: "Top songs", all: top.count > Self.fewSongs ? .topSongs(artist, top) : nil)
    ForEach(Array(top.prefix(Self.fewSongs).enumerated()), id: \.offset) { index, song in
      SongRow(song: song, note: song.album) {
        playback.play(top, from: index, source: artist.name)
      }
      .padding(.horizontal, 20)
      .padding(.vertical, 5)
    }
  }

  @ViewBuilder private func albums(_ albums: [Album]) -> some View {
    if !albums.isEmpty {
      Heading(title: "Albums")
      AlbumGrid(albums: albums, isOfArtist: true)
    }
  }

  @ViewBuilder private func short(_ albums: [Album]) -> some View {
    if !albums.isEmpty {
      TileRow(
        title: Self.short, all: albums.count > Self.fewAlbums ? .releases(Self.short, albums) : nil
      ) {
        ForEach(albums) { AlbumTile(album: $0, note: $0.yearText ?? "", width: 132) }
      }
    }
  }

  private static let short = "Singles & EPs"
  private static let fewSongs = 5
  private static let fewAlbums = 4
}

extension Artist {
  /// "2 albums · 5 singles & EPs", without those there are none of.
  fileprivate var releases: String {
    let all = Dictionary(grouping: albums, by: \.release).mapValues(\.count)
    let short =
      switch (all[.single], all[.ep]) {
      case (let singles?, let eps?): "\(written(singles + eps)) singles & EPs"
      case (let singles?, nil): count(singles, "single")
      case (nil, let eps?): count(eps, "EP")
      case (nil, nil): String?.none
      }
    return [all[.album].map { count($0, "album") }, short].compactMap(\.self)
      .joined(separator: " · ")
  }
}

/// A few lines of the text, and the rest once it is touched.
private struct About: View {
  let text: String
  @State private var isOpen = false
  @State private var height: CGFloat = 0
  @State private var wholeHeight: CGFloat = 0

  var body: some View {
    VStack(alignment: .leading, spacing: 0) {
      Heading(title: "About")
      Button {
        withAnimation { isOpen.toggle() }
      } label: {
        VStack(alignment: .leading, spacing: 6) {
          Text(text).foregroundStyle(Color.muted).lineLimit(isOpen ? nil : 3)
            .onGeometryChange(for: CGFloat.self, of: \.size.height) { height = $0 }
            .background(alignment: .top) {
              // As high as all of it would be.
              Text(text).fixedSize(horizontal: false, vertical: true).hidden()
                .onGeometryChange(for: CGFloat.self, of: \.size.height) { wholeHeight = $0 }
            }
          if isOpen || isCut {
            Text(isOpen ? "Read less" : "Read more").font(.loom(.subheadline, .semibold))
          }
        }
        .font(.loom(.subheadline))
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .disabled(!isOpen && !isCut)
      .padding(.horizontal, 20)
    }
  }

  private var isCut: Bool { wholeHeight > height + 1 }
}

struct TopSongsScreen: View {
  let artist: Artist
  let songs: [Song]

  var body: some View {
    SongsPage(title: artist.name, songs: songs, gap: .loading, page: .clear) {
      SongsHead(title: artist.name, facts: ["Top songs", count(songs.count, "song")], songs: songs)
      {
        CoverView(id: artist.picture, size: .large, corner: 26, icon: .user02)
      }
    } options: {
    }
    .lit(by: .cover(artist.picture))
  }
}

struct ReleasesScreen: View {
  let title: String
  let albums: [Album]

  var body: some View {
    ScrollView { AlbumGrid(albums: albums, isOfArtist: true).padding(.top, 10) }
      .background(Color.page)
      .navigationTitle(title)
      .navigationBarTitleDisplayMode(.inline)
  }
}
