import LoomCore
import SwiftUI

/// A list of songs under its picture, that can be searched.
struct SongsPage<Cover: View, Options: View>: View {
  let title: String
  let facts: [String]
  let songs: [Song]
  /// Its songs have a number instead of a cover.
  var isAlbum = false
  /// The one they are in, whose songs can be moved and removed.
  var playlist: Playlist?
  /// To have all of them on the phone.
  var download: DownloadButton?
  /// Shown after the songs.
  var others: SearchResult?
  /// Shown while there is nothing.
  let gap: Gap
  @ViewBuilder let cover: Cover
  /// More buttons for the bar.
  @ViewBuilder let options: Options
  @Environment(Playback.self) private var playback
  @Environment(Actions.self) private var actions
  @State private var mode = EditMode.inactive
  @State private var isSearching = false
  @State private var words = ""
  /// Nil when nothing is looked for.
  @State private var found: [SongPlace]?

  /// When any of it changes, it is looked for again.
  private struct Asked: Equatable {
    let words: String
    let songs: Int
  }

  var body: some View {
    let all = songPlaces(songs)
    List {
      Group {
        if !isSearching { head }
        if songs.isEmpty, others?.isEmpty ?? true { GapView(gap: gap) }
        if let found, found.isEmpty { GapView(gap: .empty("No songs match “\(words)”.")) }
        rows(found ?? all)
        if !isSearching, let others { ArtistsAndAlbums(found: others) }
      }
      .bareRow()
    }
    .bareList()
    .environment(\.editMode, $mode)
    .searchable(
      text: $words, isPresented: $isSearching, placement: .navigationBarDrawer, prompt: "Songs"
    )
    .autocorrectionDisabled()
    .textInputAutocapitalization(.never)
    .task(id: Asked(words: words, songs: songs.count)) { await look(in: all) }
    .navigationTitle(title)
    .navigationBarTitleDisplayMode(.inline)
    .toolbar(removing: .title)
    .toolbar {
      if mode.isEditing {
        Button("Done", image: .tick02) { withAnimation { mode = .inactive } }.tint(.primary)
      } else if songs.count > 1, !isSearching {
        Button("Search in \(title)", image: .search01) { isSearching = true }.tint(.primary)
        if canChange {
          Button("Edit", image: .grip) { withAnimation { mode = .active } }.tint(.primary)
        }
      }
      if !mode.isEditing, !isSearching { options.tint(.primary) }
    }
    .onChange(of: isSearching) { if isSearching { mode = .inactive } }
  }

  private var canChange: Bool { playlist.map { !$0.isReadOnly } ?? false }

  private func rows(_ shown: [SongPlace]) -> some View {
    let discs = isAlbum && found == nil && Set(songs.map(\.disc)).count > 1
    return ForEach(shown) { place in
      let song = place.song
      if discs, place.index == 0 || songs[place.index - 1].disc != song.disc {
        Text("Disc \(song.disc)").font(.loom(.headline, .semibold)).padding(.top, 12)
          .accessibilityAddTraits(.isHeader)
      }
      SongRow(
        song: song, isNumbered: isAlbum,
        place: playlist.map { PlaylistPlace(list: $0, index: place.index) }
      ) {
        playback.play(songs, from: place.index, source: title)
      }
    }
    .onMove(perform: mode.isEditing ? { move($0, $1) } : nil)
    .onDelete(perform: mode.isEditing ? { remove($0) } : nil)
  }

  private func move(_ from: IndexSet, _ to: Int) {
    guard let playlist, let from = from.first else { return }
    // It leaves its place before taking the new one.
    actions.move(from, to: to > from ? to - 1 : to, in: playlist)
  }

  private func remove(_ places: IndexSet) {
    guard let playlist, let index = places.first else { return }
    actions.remove(songs[index], at: index, from: playlist)
  }

  private func look(in all: [SongPlace]) async {
    if words.allSatisfy(\.isWhitespace) {
      found = nil
      return
    }
    let new = await findSongs(words, in: all)
    if !Task.isCancelled { found = new }
  }

  private var head: some View {
    VStack(spacing: 0) {
      cover.frame(width: 200, height: 200)
      Text(title).font(.loom(.title2, .bold)).padding(.top, 14).accessibilityAddTraits(.isHeader)
      Text(facts.joined(separator: " · ")).font(.loom(.subheadline)).foregroundStyle(Color.muted)
        .padding(.top, 2)
      HStack(spacing: 10) {
        PlayButtons(songs: songs, source: title)
        if !songs.isEmpty { download }
      }
      .padding(.top, 16)
    }
    .multilineTextAlignment(.center)
    .frame(maxWidth: .infinity)
    .padding(.bottom, 10)
    .deleteDisabled(true)
    .moveDisabled(true)
  }
}

/// On the row of what plays.
struct PlayingMark: View {
  @Environment(\.accent) private var accent
  @Environment(Playback.self) private var playback
  @Environment(\.accessibilityReduceMotion) private var isStill
  @ScaledMetric private var width = 14.0

  private static let rest = [0.5, 0.9, 0.35]

  /// Up and down, each bar at its own pace.
  private static func height(of bar: Int, at now: TimeInterval) -> Double {
    let beat = 1.1 - Double(bar) * 0.15
    let part = ((now + Double(bar) * 0.35) / beat).truncatingRemainder(dividingBy: 1)
    return 0.625 - 0.375 * cos(part * 2 * .pi)
  }

  var body: some View {
    let isMoving = playback.isPlaying && !isStill
    TimelineView(.animation(minimumInterval: 1 / 15, paused: !isMoving)) { time in
      Canvas { context, size in
        let now = time.date.timeIntervalSinceReferenceDate
        for (i, rest) in Self.rest.enumerated() {
          let height = size.height * (isMoving ? Self.height(of: i, at: now) : rest)
          let bar = CGRect(
            x: Double(i) * size.width * 5 / 13, y: size.height - height,
            width: size.width * 3 / 13, height: height)
          context.fill(Path(roundedRect: bar, cornerRadius: 1), with: .color(accent.color))
        }
      }
    }
    .frame(width: width, height: width * 14 / 13)
    .accessibilityElement()
    .accessibilityLabel("Now playing")
  }
}

private struct PlayingRow: ViewModifier {
  let isPlaying: Bool
  @Environment(\.accent) private var accent

  func body(content: Content) -> some View {
    content.background {
      if isPlaying {
        // As wide as the row, which has more room than what is in it.
        RoundedRectangle(cornerRadius: 14).fill(accent.row)
          .padding(.horizontal, -10).padding(.vertical, -4)
      }
    }
  }
}

extension View {
  /// The color behind the song that plays.
  func playingRow(_ isPlaying: Bool) -> some View { modifier(PlayingRow(isPlaying: isPlaying)) }
}

extension Song {
  /// Instead of its cover.
  var icon: ImageResource {
    if isLive { return .radio01 }
    return isEpisode ? .mic01 : .musicNote01
  }
}

struct SongRow: View {
  let song: Song
  var isNumbered = false
  /// Instead of who sings it.
  var note: String?
  var place: PlaylistPlace?
  let play: () -> Void
  @Environment(Playback.self) private var playback
  @Environment(Actions.self) private var actions
  @Environment(Downloads.self) private var downloads
  @Environment(\.editMode) private var mode
  @Environment(\.accent) private var accent

  var body: some View {
    let isEditing = mode?.wrappedValue.isEditing ?? false
    HStack(spacing: 0) {
      Button(action: play) { label }
        .buttonStyle(.plain)
        .allowsHitTesting(!isEditing)
      if !isEditing {
        MoreButton(label: "Options for \(song.title)") { SongMenu(song: song, place: place) }
      }
    }
    .playingRow(playback.current?.id == song.id)
    .contextMenu { if !isEditing { SongMenu(song: song, place: place) } }
    .swipeActions(edge: .leading) {
      Button("Add to queue", image: .queue01) { actions.addToQueue([song]) }
        .tint(accent.color)
    }
  }

  private var label: some View {
    let isCurrent = playback.current?.id == song.id
    return HStack(spacing: 12) {
      if isNumbered {
        Text(song.number.map(String.init) ?? "·").font(.loom(.subheadline).monospacedDigit())
          .foregroundStyle(Color.muted).frame(minWidth: 26)
      } else {
        CoverView(id: song.coverArt, corner: 6, icon: song.icon).frame(width: 44, height: 44)
      }
      VStack(alignment: .leading, spacing: 1) {
        Text(song.title).font(.loom(.body, .medium))
          .foregroundStyle(isCurrent ? accent.color : .primary)
        HStack(spacing: 4) {
          if downloads.has(song) { DownloadedMark() }
          Text(note ?? song.subtitle)
        }
        .font(.loom(.subheadline))
        .foregroundStyle(Color.muted)
      }
      .lineLimit(1)
      Spacer(minLength: 0)
      if isCurrent {
        PlayingMark()
      } else if song.duration > 0 {
        Text(clock(song.duration)).font(.loom(.subheadline).monospacedDigit())
          .foregroundStyle(Color.muted)
      }
    }
    .frame(minHeight: 44)
    .contentShape(.rect)
  }

  private func clock(_ seconds: Int) -> String {
    Duration.seconds(seconds).formatted(
      .time(pattern: seconds >= 3600 ? .hourMinuteSecond : .minuteSecond))
  }
}
