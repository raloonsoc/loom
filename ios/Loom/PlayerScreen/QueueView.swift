import LoomCore
import SwiftUI

/// What plays and what follows. Songs are dragged to change their order.
struct QueueView: View {
  @Environment(Playback.self) private var playback
  @Environment(\.accent) private var accent

  /// Everything goes in one list, since a song can move from one group to the other.
  private enum Row: Identifiable {
    case nowTitle
    case now(Song)
    case nothing
    case manualTitle
    case listTitle(String?)
    case song(QueueItem)

    var id: Int {
      switch self {
      case .manualTitle: -1
      case .listTitle: -2
      case .nowTitle: -3
      case .now: -4
      case .nothing: -5
      case .song(let item): item.id
      }
    }

    var item: QueueItem? { if case .song(let item) = self { item } else { nil } }
  }

  private var rows: [Row] {
    let queue = playback.queue
    let next = queue.upcoming.map(Row.song)
    let manual = queue.pendingManual
    let now = queue.current.map { [Row.nowTitle, .now($0.song)] } ?? []
    if next.isEmpty { return now + [.nothing] }
    return now + (manual > 0 ? [.manualTitle] : []) + next.prefix(manual)
      + (next.count > manual ? [.listTitle(queue.source)] : []) + next.dropFirst(manual)
  }

  var body: some View {
    let rows = rows
    List {
      ForEach(rows) { row in
        view(row)
          .moveDisabled(row.item == nil)
          .listRowBackground(Color.clear)
          .listRowSeparator(.hidden)
          .listRowInsets(.init(top: 0, leading: 20, bottom: 0, trailing: 20))
      }
      .onMove { from, to in
        if let from = from.first { move(rows, from, to) }
      }
    }
    .listStyle(.plain)
    .scrollContentBackground(.hidden)
    .environment(\.defaultMinListRowHeight, 0)
    .mask(Self.edge)
  }

  private static let edge = LinearGradient(
    stops: [.init(color: .black, location: 0.88), .init(color: .clear, location: 1)],
    startPoint: .top, endPoint: .bottom)

  private func title(_ text: String) -> some View {
    Text(text).font(.loom(14, relativeTo: .subheadline, .semibold)).foregroundStyle(Color.soft)
      .lineLimit(1)
      .accessibilityAddTraits(.isHeader)
      .frame(maxWidth: .infinity, minHeight: 34, alignment: .leading)
  }

  private func line(
    _ song: Song, _ weight: LoomFont, @ViewBuilder trailing: () -> some View
  ) -> some View {
    HStack(spacing: 12) {
      CoverView(id: song.coverArt, corner: 13, icon: song.icon).frame(width: 46, height: 46)
      VStack(alignment: .leading, spacing: 1) {
        Text(song.title).font(.loom(.callout, weight))
        Text(song.subtitle).font(.loom(14, relativeTo: .subheadline))
          .foregroundStyle(Color.soft)
      }
      .lineLimit(1)
      Spacer(minLength: 0)
      trailing()
    }
    .padding(.leading, 9)
    .padding(.trailing, 12)
    .padding(.vertical, 8)
    .contentShape(.rect(cornerRadius: 22))
  }

  @ViewBuilder private func view(_ row: Row) -> some View {
    switch row {
    case .nowTitle: title("Now playing").padding(.top, 8)
    case .now(let song):
      line(song, .semibold) { PlayingMark() }
        .background(accent.color.opacity(0.15), in: .rect(cornerRadius: 22))
        .overlay {
          RoundedRectangle(cornerRadius: 22).strokeBorder(accent.color.opacity(0.4), lineWidth: 1)
        }
        .accessibilityElement(children: .combine)
    case .nothing:
      Text("Nothing after this song").font(.loom(.subheadline)).foregroundStyle(Color.soft)
        .frame(maxWidth: .infinity)
        .padding(.top, 40)
    case .manualTitle:
      HStack {
        title("Next in queue")
        Button("Clear") { withAnimation { playback.edit { $0.clearManual() } } }
          .font(.loom(14, relativeTo: .subheadline, .semibold)).buttonStyle(.borderless)
          .foregroundStyle(Color.primary)
      }
      .padding(.top, 14)
    case .listTitle(let source):
      title(source.map { "Next from \($0)" } ?? "Up next").padding(.top, 14)
    case .song(let item):
      HStack(spacing: 0) {
        Button {
          playback.jump(to: item.id)
        } label: {
          line(item.song, .medium) {
            if item.song.duration > 0 {
              Text(TimeInterval(item.song.duration).clock)
                .font(.loom(14, relativeTo: .subheadline).monospacedDigit())
                .foregroundStyle(Color.soft)
            }
          }
        }
        .buttonStyle(.plain)
        .contextMenu { SongMenu(song: item.song) }
        // Out of the menu, so holding it always moves the song.
        Icon(.grip, 20).foregroundStyle(Color.soft).padding(.leading, 4).padding(.trailing, 12)
          .frame(maxHeight: .infinity)
          .contentShape(.rect)
      }
      .swipeActions {
        // Without a color of its own it would take the one of the cover.
        Button("Remove", role: .destructive) { playback.edit { $0.remove(item.id) } }.tint(.red)
      }
    }
  }

  private func move(_ rows: [Row], _ from: Int, _ to: Int) {
    guard let song = rows[from].item else { return }
    // The song it takes the place of, past any title.
    let target =
      to > from ? rows[..<to].compactMap(\.item).last : rows[to...].compactMap(\.item).first
    if let target { playback.edit { $0.move(song.id, to: target.id) } }
  }
}
