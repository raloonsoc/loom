import LoomCore
import SwiftUI

/// Plays what the server got last.
struct NewestAlbumsButton: View {
  let accounts: Accounts
  @Environment(Playback.self) private var playback
  @State private var isBusy = false

  private static let count = 5

  var body: some View {
    Button("Play the newest albums") {
      isBusy = true
      Task {
        defer { isBusy = false }
        do { try await play() } catch { playback.problem = error.friendly }
      }
    }
    .buttonStyle(.glassProminent)
    .foregroundStyle(Color.page)
    .disabled(isBusy)
  }

  private func play() async throws {
    guard let client = accounts.current.flatMap(accounts.client) else { return }
    var songs: [Song] = []
    for album in try await client.albumPage(.sorted(.added), size: Self.count).albums {
      songs += try await client.album(album.id).songs
    }
    playback.play(songs, source: "Newest albums")
  }
}
