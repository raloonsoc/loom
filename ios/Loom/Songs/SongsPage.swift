import LoomCore
import SwiftUI

/// A list of songs under its picture.
struct SongsPage<Cover: View>: View {
  let title: String
  let facts: [String]
  let songs: [Song]
  /// Its songs have a number instead of a cover.
  var isAlbum = false
  /// Shown while there are no songs.
  let gap: Gap
  @ViewBuilder let cover: Cover
  @Environment(Playback.self) private var playback

  var body: some View {
    List {
      Group {
        head
        if songs.isEmpty { GapView(gap: gap) }
        let discs = isAlbum && Set(songs.map(\.disc)).count > 1
        // The same song may be there twice.
        ForEach(Array(songs.enumerated()), id: \.offset) { index, song in
          if discs, index == 0 || songs[index - 1].disc != song.disc {
            Text("Disc \(song.disc)").font(.headline).padding(.top, 12)
              .accessibilityAddTraits(.isHeader)
          }
          SongRow(song: song, isNumbered: isAlbum) {
            playback.play(songs, from: index, source: title)
          }
        }
      }
      .listRowBackground(Color.clear)
      .listRowSeparator(.hidden)
      .listRowInsets(.init(top: 5, leading: 20, bottom: 5, trailing: 20))
    }
    .listStyle(.plain)
    .scrollContentBackground(.hidden)
    .background(Color.page)
    .navigationTitle(title)
    .navigationBarTitleDisplayMode(.inline)
    .toolbar(removing: .title)
  }

  private var head: some View {
    VStack(spacing: 0) {
      cover.frame(width: 200, height: 200)
      Text(title).font(.title2.bold()).padding(.top, 14).accessibilityAddTraits(.isHeader)
      Text(facts.joined(separator: " · ")).font(.subheadline).foregroundStyle(Color.muted)
        .padding(.top, 2)
      HStack(spacing: 10) {
        Button {
          playback.play(songs, source: title)
        } label: {
          Label("Play", systemImage: "play.fill").frame(maxWidth: .infinity)
        }
        .buttonStyle(.glassProminent)
        .foregroundStyle(Color.page)
        Button {
          playback.shuffle(songs, source: title)
        } label: {
          Label("Shuffle", systemImage: "shuffle").frame(maxWidth: .infinity)
        }
        .buttonStyle(.glass)
      }
      // The style of the labels of a list gives another color to the icon.
      .labelStyle(.titleAndIcon)
      .fontWeight(.semibold)
      .controlSize(.large)
      .disabled(songs.isEmpty)
      .padding(.top, 16)
    }
    .multilineTextAlignment(.center)
    .frame(maxWidth: .infinity)
    .padding(.bottom, 10)
  }
}

struct SongRow: View {
  let song: Song
  let isNumbered: Bool
  let play: () -> Void
  @Environment(Playback.self) private var playback

  var body: some View {
    let isCurrent = playback.current?.id == song.id
    Button(action: play) {
      HStack(spacing: 12) {
        if isNumbered {
          Text(song.number.map(String.init) ?? "·").font(.subheadline.monospacedDigit())
            .foregroundStyle(Color.muted).frame(minWidth: 26)
        } else {
          CoverView(id: song.coverArt, corner: 6).frame(width: 44, height: 44)
        }
        VStack(alignment: .leading, spacing: 1) {
          Text(song.title).font(.body.weight(.medium))
            .foregroundStyle(isCurrent ? Color.accentColor : .primary)
          Text(song.subtitle).font(.subheadline).foregroundStyle(Color.muted)
        }
        .lineLimit(1)
        Spacer(minLength: 0)
        if isCurrent {
          Image(systemName: "waveform").foregroundStyle(Color.accentColor)
            .symbolEffect(.variableColor.iterative, isActive: playback.isPlaying)
            .accessibilityLabel("Now playing")
        } else if song.duration > 0 {
          Text(clock(song.duration)).font(.subheadline.monospacedDigit())
            .foregroundStyle(Color.muted)
        }
      }
      .frame(minHeight: 44)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
  }

  private func clock(_ seconds: Int) -> String {
    Duration.seconds(seconds).formatted(
      .time(pattern: seconds >= 3600 ? .hourMinuteSecond : .minuteSecond))
  }
}
