import LoomCore
import SwiftUI

struct NotInterestedScreen: View {
  @Environment(ForYou.self) private var suggestions
  @Environment(Actions.self) private var actions

  var body: some View {
    List {
      Group {
        if suggestions.hidden.isEmpty {
          GapView(gap: .empty("Songs you mark as “Not interested” appear here."))
        }
        ForEach(suggestions.hidden) { song in
          HStack(spacing: 0) {
            RowLabel(title: song.title, note: song.subtitle) {
              CoverView(id: song.coverArt, corner: 6)
            }
            Button("Suggest \(song.title) again", systemImage: "arrow.uturn.backward") {
              withAnimation { actions.suggestAgain(song) }
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            .foregroundStyle(Color.muted)
            .frame(minWidth: 44, minHeight: 44)
          }
        }
      }
      .bareRow()
    }
    .bareList()
    .navigationTitle("Not interested")
    .navigationBarTitleDisplayMode(.inline)
    .task { await suggestions.open() }
  }
}
