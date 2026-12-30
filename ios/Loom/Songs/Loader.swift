import SwiftUI

/// Shows what was kept of something, and then what the server says.
struct Loader<Content, Shown: View>: View {
  let load: @MainActor (_ show: @escaping (Content) -> Void) async throws -> Void
  /// With what goes in its place while there is nothing.
  @ViewBuilder let page: (Content?, Gap?) -> Shown
  @State private var content: Content?
  @State private var problem: String?
  @State private var attempt = 0

  var body: some View {
    page(content, gap)
      .task(id: attempt) {
        problem = nil
        do {
          try await load { content = $0 }
        } catch {
          if !Task.isCancelled { problem = error.friendly }
        }
      }
  }

  private var gap: Gap? {
    if content != nil { return nil }
    return problem.map { .failed($0) { attempt += 1 } } ?? .loading
  }
}
