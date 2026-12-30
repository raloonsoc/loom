import LoomCore
import SwiftUI

struct LyricsView: View {
  let song: Song
  @Environment(Playback.self) private var playback
  @State private var lyrics: Lyrics?
  @State private var problem: String?
  @State private var isLoaded = false
  @State private var attempt = 0
  @State private var line = -1
  /// Someone reading ahead is left alone for a while.
  @State private var touchedAt = Date.distantPast

  var body: some View {
    Group {
      if let lyrics, !lyrics.isEmpty {
        if lyrics.isSynced { synced(lyrics) } else { plain(lyrics) }
      } else if let problem {
        ContentUnavailableView {
          Label("Couldn't load the lyrics", systemImage: "quote.bubble")
        } description: {
          Text(problem)
        } actions: {
          Button("Try again") { attempt += 1 }.buttonStyle(.bordered)
        }
      } else if isLoaded {
        ContentUnavailableView("No lyrics for this song", systemImage: "quote.bubble")
      } else {
        ProgressView()
      }
    }
    .task(id: attempt) { await load() }
  }

  private func load() async {
    problem = nil
    do {
      lyrics = try await playback.lyrics(of: song)
      isLoaded = true
    } catch {
      if !Task.isCancelled { problem = error.friendly }
    }
  }

  private func plain(_ lyrics: Lyrics) -> some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 8) {
        ForEach(Array(lyrics.lines.enumerated()), id: \.offset) { Text($1.text) }
      }
      .font(.title3.weight(.semibold))
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(24)
    }
    .mask(Self.edges)
  }

  private func synced(_ lyrics: Lyrics) -> some View {
    ScrollViewReader { scroll in
      ScrollView {
        VStack(alignment: .leading, spacing: 18) {
          ForEach(Array(lyrics.lines.enumerated()), id: \.offset) { i, text in
            row(text, away: abs(i - line)).id(i)
          }
        }
        .padding(.horizontal, 24)
        .padding(.top, 48)
        // Lets the last lines reach the place of the one being sung.
        Color.clear.containerRelativeFrame(.vertical) { height, _ in height * 0.6 }
      }
      .mask(Self.edges)
      .onScrollPhaseChange { _, phase in
        if phase == .interacting || phase == .decelerating { touchedAt = .now }
      }
      .onChange(of: line, initial: true) {
        guard Date.now.timeIntervalSince(touchedAt) > 4 else { return }
        withAnimation(.easeInOut(duration: 0.45)) {
          scroll.scrollTo(max(line, 0), anchor: UnitPoint(x: 0.5, y: 0.3))
        }
      }
    }
    .task(id: "\(playback.isPlaying) \(playback.jumps)") {
      repeat {
        let now = lyrics.lineShown(at: Int(playback.position * 1000))
        if now != line { line = now }
        try? await Task.sleep(for: .milliseconds(100))
      } while !Task.isCancelled && playback.isPlaying
    }
    .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
    .onDisappear { UIApplication.shared.isIdleTimerDisabled = false }
  }

  private func row(_ text: LyricLine, away: Int) -> some View {
    Button {
      touchedAt = .distantPast
      playback.seek(to: Double(text.start ?? 0) / 1000)
    } label: {
      Group {
        if away == 0, !text.words.isEmpty {
          SungLine(line: text)
        } else {
          Text(text.text.isEmpty ? "♪" : text.text)
            .opacity(away == 0 ? 1 : away == 1 ? SungLine.dim : away == 2 ? 0.3 : 0.2)
        }
      }
      .font(SungLine.font)
      .multilineTextAlignment(.leading)
      .frame(maxWidth: .infinity, alignment: .leading)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .animation(.easeInOut(duration: 0.25), value: away)
  }

  private static let edges = LinearGradient(
    stops: [
      .init(color: .clear, location: 0), .init(color: .black, location: 0.1),
      .init(color: .black, location: 0.88), .init(color: .clear, location: 1),
    ], startPoint: .top, endPoint: .bottom)
}
