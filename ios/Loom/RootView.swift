import SwiftUI

struct RootView: View {
  var body: some View {
    ContentUnavailableView(
      "Loom", systemImage: "music.note", description: Text("Signing in is not ready yet."))
  }
}

#Preview {
  RootView()
}
