import LoomCore
import SwiftUI

struct LyricsView: View {
  let song: Song
  @Environment(Playback.self) private var playback
  @Environment(Library.self) private var library
  @State private var lyrics: Lyrics?
  @State private var problem: String?
  @State private var isLoaded = false
  @State private var attempt = 0
  @State private var line = -1
  @Environment(\.accessibilityReduceMotion) private var isStill
  /// Someone reading ahead is left alone for a while.
  @State private var touchedAt = Date.distantPast

  var body: some View {
    Group {
      if let lyrics, !lyrics.isEmpty {
        if lyrics.isSynced { synced(lyrics) } else { plain(lyrics) }
      } else if let problem {
        ContentUnavailableView {
          Label("Couldn't load the lyrics", icon: .mic01, 44)
        } description: {
          Text(problem)
        } actions: {
          Button("Try again") { attempt += 1 }.buttonStyle(.bordered)
        }
      } else if isLoaded {
        ContentUnavailableView {
          Label("No lyrics for this song", icon: .mic01, 44)
        }
      } else {
        ProgressView()
      }
    }
    .task(id: attempt) { await load() }
  }

  private func load() async {
    problem = nil
    do {
      lyrics = try await library.lyrics(of: song)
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
      .font(.loom(.title3, .semibold))
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(24)
    }
    .mask(Self.edges)
  }

  private func synced(_ lyrics: Lyrics) -> some View {
    ScrollViewReader { scroll in
      ScrollView {
        VStack(alignment: .leading, spacing: 20) {
          ForEach(Array(lyrics.lines.enumerated()), id: \.offset) { i, text in
            row(text, isSung: i == line, strength: Lyrics.strength(of: i, whileSinging: line))
              // Its top is what goes to the place of the one being sung, however long it is.
              .overlay(alignment: .top) { Color.clear.frame(height: 0).id(Top(line: i)) }
          }
        }
        .padding(.horizontal, 24)
        .padding(.top, 48)
        // Lets the last lines reach the place of the one being sung.
        Color.clear.containerRelativeFrame(.vertical) { height, _ in height * 2 / 3 }
      }
      .mask(Self.edges)
      .onScrollPhaseChange { _, phase in
        if phase == .interacting || phase == .decelerating { touchedAt = .now }
      }
      .onChange(of: line, initial: true) {
        guard Date.now.timeIntervalSince(touchedAt) > 4 else { return }
        withAnimation(isStill ? nil : Self.glide) {
          scroll.scrollTo(Top(line: max(line, 0)), anchor: UnitPoint(x: 0.5, y: 1 / 3))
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

  /// The rows are already known by their number.
  private struct Top: Hashable { let line: Int }

  private func row(_ text: LyricLine, isSung: Bool, strength: Double) -> some View {
    Button {
      touchedAt = .distantPast
      playback.seek(to: Double(text.start ?? 0) / 1000)
    } label: {
      Group {
        if isSung, !text.words.isEmpty {
          SungLine(line: text)
        } else {
          Text(text.text.isEmpty ? "♪" : text.text)
            .opacity(strength)
        }
      }
      .font(SungLine.font)
      .tracking(SungLine.tracking)
      .multilineTextAlignment(.leading)
      .frame(maxWidth: .infinity, alignment: .leading)
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .animation(isStill ? nil : Self.fade, value: strength)
  }

  /// The same movements as on the desktop.
  private static let glide = Animation.spring(duration: 0.25, bounce: 0)
  private static let fade = Animation.timingCurve(0.22, 1, 0.36, 1, duration: 0.25)
  private static let edges = LinearGradient(
    stops: [
      .init(color: .clear, location: 0), .init(color: .black, location: 0.1),
      .init(color: .black, location: 0.88), .init(color: .clear, location: 1),
    ], startPoint: .top, endPoint: .bottom)
}
