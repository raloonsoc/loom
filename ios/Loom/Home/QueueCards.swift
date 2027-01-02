import LoomCore
import SwiftUI

/// The queue that another app left, and the one that was here before going on with it.
struct QueueCards: View {
  @Environment(Playback.self) private var playback

  var body: some View {
    let shared = playback.shared
    if let offer = shared.offer, let song = offer.song {
      QueueCard(from: "From \(offer.origin)", song: song, action: "Continue") {
        playback.continueOffer()
      } dismiss: {
        shared.dismissOffer()
      }
    }
    if let song = shared.parked?.queue.current?.song {
      QueueCard(from: "Your queue on this phone", song: song, action: "Return") {
        playback.returnToParked()
      } dismiss: {
        shared.dismissParked()
      }
    }
  }
}

private struct QueueCard: View {
  let from: String
  let song: Song
  let action: LocalizedStringKey
  let accept: () -> Void
  let dismiss: () -> Void
  @Environment(\.dynamicTypeSize) private var type

  var body: some View {
    // The buttons go under the song when they would leave it no space.
    let layout =
      type >= .xxLarge
      ? AnyLayout(VStackLayout(alignment: .leading, spacing: 10))
      : AnyLayout(HStackLayout(spacing: 8))
    layout {
      HStack(spacing: 10) {
        CoverView(id: song.coverArt, corner: 14).frame(width: 46, height: 46)
        VStack(alignment: .leading, spacing: 1) {
          Text(from).font(.loom(.footnote)).foregroundStyle(Color.muted).lineLimit(2)
          Text(song.title).font(.loom(14, relativeTo: .subheadline, .semibold)).rowLines()
          if !song.subtitle.isEmpty {
            Text(song.subtitle).font(.loom(.footnote)).foregroundStyle(Color.muted).rowLines()
          }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
      }
      .accessibilityElement(children: .combine)
      buttons
    }
    .padding(7)
    .background(Color.primary.opacity(0.08), in: .rect(cornerRadius: 20))
    .padding(.horizontal, 20)
    .padding(.bottom, 12)
  }

  private var buttons: some View {
    HStack(spacing: 0) {
      Button {
        withAnimation { accept() }
      } label: {
        Text(action).font(.loom(.subheadline, .semibold)).lineLimit(1)
      }
      .buttonStyle(.glassProminent)
      .tint(.primary)
      .foregroundStyle(Color.page)
      Button {
        withAnimation { dismiss() }
      } label: {
        Icon(.cancel01, 18).foregroundStyle(Color.muted).frame(minWidth: 44, minHeight: 44)
          .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityLabel("Dismiss")
    }
    .fixedSize()
  }
}
