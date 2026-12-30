import SwiftUI

/// What goes where there is nothing to show.
enum Gap {
  case loading
  case failed(String, retry: () -> Void)
  case empty(String)
}

struct GapView: View {
  let gap: Gap

  var body: some View {
    Group {
      switch gap {
      case .loading: ProgressView().controlSize(.large)
      case .failed(let problem, let retry):
        VStack(spacing: 14) {
          Text(problem).foregroundStyle(Color.muted)
          Button("Try again", action: retry).buttonStyle(.bordered)
        }
      case .empty(let notice): Text(notice).foregroundStyle(Color.muted)
      }
    }
    .multilineTextAlignment(.center)
    .frame(maxWidth: .infinity)
    .padding(.horizontal, 32)
    .padding(.vertical, 40)
  }
}
