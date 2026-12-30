import LoomCore
import SwiftUI

struct PlaylistsScreen: View {
  @Environment(Playlists.self) private var playlists
  @Environment(Actions.self) private var actions
  @Environment(ForYou.self) private var suggestions
  @State private var mode = EditMode.inactive

  var body: some View {
    let all = playlists.all ?? []
    List {
      Group {
        if !mode.isEditing { madeForYou.wideRow() }
        yours(all)
        if all.isEmpty { gap }
        ForEach(all) { list in row(list) }
          .onMove(perform: mode.isEditing ? { from, to in move(all, from, to) } : nil)
      }
      .bareRow()
    }
    .bareList(on: .clear)
    .background { Glow() }
    .environment(\.editMode, $mode)
    .refreshable { await playlists.open() }
    .navigationTitle("Playlists")
    .toolbarTitleDisplayMode(.inlineLarge)
    .toolbar {
      if mode.isEditing {
        Button("Done", image: .tick02) { withAnimation { mode = .inactive } }.tint(.primary)
      } else {
        Button("New playlist", image: .add01) { actions.naming = .new([]) }.tint(.primary)
      }
    }
    .task { await playlists.open() }
    .task { await suggestions.open() }
  }

  private var madeForYou: some View {
    ScrollView(.horizontal) {
      LazyHStack(alignment: .top, spacing: 12) {
        Tile(title: "Favorites", page: .favorites, width: Self.madeWidth) {
          Picture(.mixFavorites, corner: 18)
        }
        ForEach(suggestions.mixes) { mix in
          Tile(title: mix.name, page: .mix(mix), width: Self.madeWidth) {
            MixCover(mix: mix, corner: 18)
          }
        }
      }
    }
    .contentMargins(.horizontal, 20, for: .scrollContent)
    .scrollIndicators(.hidden)
  }

  private func yours(_ all: [Playlist]) -> some View {
    HStack {
      Text("Your playlists").font(.loom(.title3, .bold)).accessibilityAddTraits(.isHeader)
      Spacer()
      if all.count > 1, !mode.isEditing { sortMenu(all).foregroundStyle(Color.muted) }
    }
    .frame(minHeight: 44)
    .padding(.top, 8)
    .moveDisabled(true)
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
    Menu {
      Picker("Sort playlists", selection: sort(all)) {
        Text("Name").tag(PlaylistSort.name)
        Text("Recently updated").tag(PlaylistSort.recent)
        Text("My order").tag(PlaylistSort.custom)
      }
      if playlists.order.sort == .custom {
        Button("Change my order", image: .grip) {
          withAnimation { mode = .active }
        }
      }
    } label: {
      Icon(.arrowUpDown).frame(width: 40, height: 44, alignment: .trailing).contentShape(.rect)
    }
    .accessibilityLabel("Sort playlists")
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

  private static let madeWidth: CGFloat = 116
}
