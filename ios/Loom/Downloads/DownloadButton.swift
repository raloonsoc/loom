import LoomCore
import SwiftUI

/// Brings a list to the phone, and shows how far it is.
struct DownloadButton: View {
  let key: DownloadList.Key
  let start: () -> Void
  @Environment(Actions.self) private var actions
  @Environment(Downloads.self) private var downloads
  @Environment(\.accent) private var accent

  var body: some View {
    let progress = downloads.progress[key]
    Group {
      if let progress {
        Menu {
          if !progress.isComplete { Text("\(progress.done) of \(progress.total) songs") }
          RemoveDownloadButton { actions.removeDownload(key) }
        } label: {
          icon(progress)
        }
        .accessibilityLabel(progress.isComplete ? "Downloaded" : "Downloading")
        .accessibilityValue(progress.isComplete ? "" : "\(progress.done) of \(progress.total)")
      } else {
        Button(action: start) { icon(nil) }.accessibilityLabel("Download")
      }
    }
    .buttonStyle(.glass)
    .tint(.primary)
    .buttonBorderShape(.circle)
    .controlSize(.large)
  }

  private func icon(_ progress: DownloadProgress?) -> some View {
    Icon(progress?.isComplete == true ? .tick02 : .download, fixed: 22)
      .foregroundStyle(progress == nil ? Color.primary : accent.color)
      .frame(width: 24, height: 24)
      .overlay {
        if let progress, !progress.isComplete {
          Circle().stroke(Color.primary.opacity(0.15), lineWidth: 2.5).padding(-6)
          Circle().trim(from: 0, to: Double(progress.done) / Double(max(progress.total, 1)))
            .stroke(accent.color, style: .init(lineWidth: 2.5, lineCap: .round))
            .rotationEffect(.degrees(-90)).padding(-6)
            .animation(.easeOut, value: progress.done)
        }
      }
  }
}

/// Beside what is on the phone.
struct DownloadedMark: View {
  @Environment(\.accent) private var accent

  var body: some View {
    Icon(.tick02, 12, relativeTo: .caption).foregroundStyle(Color.page)
      .padding(1.5).background(accent.color, in: .circle)
      .accessibilityElement()
      .accessibilityLabel("Downloaded")
  }
}
