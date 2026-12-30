import LoomCore
import SwiftUI

/// What plays next. Songs are dragged to change their order.
struct QueueView: View {
  @Environment(Playback.self) private var playback

  /// Everything goes in one list, since a song can move from one group to the other.
  private enum Row: Identifiable {
    case manualTitle
    case listTitle(String?)
    case song(QueueItem)

    var id: Int {
      switch self {
      case .manualTitle: -1
      case .listTitle: -2
      case .song(let item): item.id
      }
    }

    var item: QueueItem? { if case .song(let item) = self { item } else { nil } }
  }

  private var rows: [Row] {
    let queue = playback.queue
    let next = queue.upcoming.map(Row.song)
    let manual = queue.pendingManual
    return (manual > 0 ? [.manualTitle] : []) + next.prefix(manual)
      + (next.count > manual ? [.listTitle(queue.source)] : []) + next.dropFirst(manual)
  }

  var body: some View {
    let rows = rows
    if rows.isEmpty {
      ContentUnavailableView {
        Label("Nothing after this song", icon: .queue01, 44)
      }
    } else {
      List {
        ForEach(rows) { row in
          view(row)
            .moveDisabled(row.item == nil)
            .listRowBackground(Color.clear)
            .listRowSeparator(.hidden)
            .listRowInsets(.init(top: 5, leading: 20, bottom: 5, trailing: 20))
        }
        .onMove { from, to in
          if let from = from.first { move(rows, from, to) }
        }
      }
      .listStyle(.plain)
      .scrollContentBackground(.hidden)
      .environment(\.defaultMinListRowHeight, 0)
    }
  }

  @ViewBuilder private func view(_ row: Row) -> some View {
    switch row {
    case .manualTitle:
      HStack {
        Text("Next in queue").font(.loom(.headline, .semibold)).accessibilityAddTraits(.isHeader)
        Spacer()
        Button("Clear") { withAnimation { playback.edit { $0.clearManual() } } }
          .font(.loom(.subheadline, .semibold)).buttonStyle(.borderless)
          .foregroundStyle(Color.primary)
      }
      .padding(.top, 8)
    case .listTitle(let source):
      Text(source.map { "Next from \($0)" } ?? "Up next").font(.loom(.headline, .semibold))
        .lineLimit(1)
        .accessibilityAddTraits(.isHeader)
        .padding(.top, 8)
    case .song(let item):
      Button {
        playback.jump(to: item.id)
      } label: {
        HStack(spacing: 12) {
          CoverView(id: item.song.coverArt, corner: 6, icon: item.song.icon).frame(
            width: 44, height: 44)
          VStack(alignment: .leading, spacing: 1) {
            Text(item.song.title).font(.loom(.body, .medium))
            Text(item.song.subtitle).font(.loom(.subheadline)).foregroundStyle(Color.soft)
          }
          .lineLimit(1)
          Spacer(minLength: 0)
        }
        .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .contextMenu { SongMenu(song: item.song) }
      .swipeActions {
        Button("Remove", role: .destructive) { playback.edit { $0.remove(item.id) } }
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
