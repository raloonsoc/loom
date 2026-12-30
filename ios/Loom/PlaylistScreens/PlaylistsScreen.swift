import LoomCore
import SwiftUI

struct PlaylistsScreen: View {
  @Environment(Playlists.self) private var playlists
  @Environment(Actions.self) private var actions
  @State private var mode = EditMode.inactive

  var body: some View {
    let all = playlists.all ?? []
    List {
      Group {
        if all.isEmpty { gap }
        ForEach(all) { list in row(list) }
          .onMove(perform: mode.isEditing ? { from, to in move(all, from, to) } : nil)
      }
      .bareRow()
    }
    .bareList()
    .environment(\.editMode, $mode)
    .refreshable { await playlists.open() }
    .navigationTitle("Playlists")
    .toolbar {
      if mode.isEditing {
        Button("Done", systemImage: "checkmark") { withAnimation { mode = .inactive } }
      } else {
        if all.count > 1 { sortMenu(all) }
        Button("New playlist", systemImage: "plus") { actions.naming = .new([]) }
      }
    }
    .task { await playlists.open() }
  }

  private func row(_ list: Playlist) -> some View {
    HStack(spacing: 0) {
      NavigationLink(value: Page.playlist(list)) { PlaylistLabel(list: list) }.rowLink()
      if !mode.isEditing {
        MoreButton(label: "Options for \(list.name)") { PlaylistMenu(list: list) }
      }
    }
    .contextMenu { if !mode.isEditing { PlaylistMenu(list: list) } }
  }

  private var gap: some View {
    let isUnknown = playlists.all == nil
    return VStack(spacing: 0) {
      if let error = playlists.error, isUnknown {
        GapView(gap: .failed(error.friendly) { Task { await playlists.open() } })
      } else if isUnknown {
        GapView(gap: .loading)
      } else {
        GapView(gap: .empty("No playlists yet."))
        Button("New playlist") { actions.naming = .new([]) }.buttonStyle(.bordered)
      }
    }
    .frame(maxWidth: .infinity)
  }

  private func sortMenu(_ all: [Playlist]) -> some View {
    Menu("Sort playlists", systemImage: "arrow.up.arrow.down") {
      Picker("Sort playlists", selection: sort(all)) {
        Text("Name").tag(PlaylistSort.name)
        Text("Recently updated").tag(PlaylistSort.recent)
        Text("My order").tag(PlaylistSort.custom)
      }
      if playlists.order.sort == .custom {
        Button("Change my order", systemImage: "line.3.horizontal") {
          withAnimation { mode = .active }
        }
      }
    }
  }

  private func sort(_ all: [Playlist]) -> Binding<PlaylistSort> {
    Binding(
      get: { playlists.order.sort },
      set: { sort in
        var order = playlists.order
        order.sort = sort
        // The first time, it starts from what is on screen.
        if sort == .custom, order.custom.isEmpty { order.custom = all.map(\.id) }
        withAnimation {
          arrange(order)
          if sort == .custom { mode = .active }
        }
      })
  }

  private func move(_ all: [Playlist], _ from: IndexSet, _ to: Int) {
    var ids = all.map(\.id)
    ids.move(fromOffsets: from, toOffset: to)
    arrange(PlaylistOrder(sort: .custom, custom: ids))
  }

  private func arrange(_ order: PlaylistOrder) { playlists.arrange(order) }
}
