import LoomCore
import PhotosUI
import SwiftUI

extension View {
  /// What the menus ask for. Only the page that is over the others can show it.
  func questions(isOnTop: Bool = true) -> some View { modifier(Questions(isOnTop: isOnTop)) }

  /// Where the messages appear, over what does not move.
  func messages() -> some View { overlay(alignment: .bottom) { MessageView() } }
}

private struct Questions: ViewModifier {
  let isOnTop: Bool
  @Environment(Actions.self) private var actions
  /// The one whose cover is being chosen, which goes on after the photos are closed.
  @State private var covering: Playlist?
  @State private var picture: PhotosPickerItem?

  func body(content: Content) -> some View {
    @Bindable var actions = actions
    content
      .photosPicker(
        isPresented: Binding(
          get: { isOnTop && actions.covering != nil }, set: { if !$0 { actions.covering = nil } }),
        selection: $picture, matching: .images
      )
      .onChange(of: actions.covering) { if let list = actions.covering { covering = list } }
      .onChange(of: picture) {
        if let picture, let covering { actions.setCover(of: covering, to: picture) }
        picture = nil
      }
      .sheet(item: isOnTop ? $actions.picked : .constant(nil)) { PlaylistPicker(songs: $0.songs) }
      .naming(isOnTop ? $actions.naming : .constant(nil))
      .alert(
        "Delete \(actions.deleting?.name ?? "")?",
        isPresented: Binding(
          get: { isOnTop && actions.deleting != nil }, set: { if !$0 { actions.deleting = nil } }),
        presenting: actions.deleting
      ) { list in
        Button("Delete", role: .destructive) { actions.delete(list) }
        Button("Cancel", role: .cancel) {}
      } message: { _ in
        Text(
          "It will be deleted from the server for all your devices. The songs stay in your library."
        )
      }
  }
}

extension View {
  fileprivate func naming(
    _ naming: Binding<Actions.Naming?>, done: @escaping () -> Void = {}
  ) -> some View {
    modifier(NamingAlert(naming: naming, done: done))
  }
}

private struct NamingAlert: ViewModifier {
  @Binding var naming: Actions.Naming?
  let done: () -> Void
  @Environment(Actions.self) private var actions
  @State private var name = ""

  func body(content: Content) -> some View {
    content
      .alert(
        title, isPresented: Binding(get: { naming != nil }, set: { if !$0 { naming = nil } }),
        presenting: naming
      ) { naming in
        TextField("Name", text: $name)
        Button("Save") { save(naming) }.disabled(written.isEmpty)
        Button("Cancel", role: .cancel) {}
      }
      .onChange(of: naming != nil) {
        switch naming {
        case .old(let list): name = list.name
        case .new(_, let usual): name = usual
        case nil: break
        }
      }
  }

  private var title: String {
    if case .old = naming { "Rename playlist" } else { "New playlist" }
  }

  private var written: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

  private func save(_ naming: Actions.Naming) {
    switch naming {
    case .new(let songs, _): actions.create(written, with: songs)
    case .old(let list): actions.rename(list, to: written)
    }
    done()
  }
}

/// Where to add some songs.
private struct PlaylistPicker: View {
  let songs: [Song]
  @Environment(Actions.self) private var actions
  @Environment(Playlists.self) private var playlists
  @Environment(\.dismiss) private var dismiss
  @Environment(\.accent) private var accent
  @State private var naming: Actions.Naming?

  var body: some View {
    NavigationStack {
      List {
        Group {
          Button {
            naming = .new(songs)
          } label: {
            HStack(spacing: 12) {
              Icon(.add01, 24).foregroundStyle(accent.color)
                .frame(width: 44, height: 44)
                .background(Color.surface, in: .rect(cornerRadius: 8))
              Text("New playlist").font(.loom(.body, .medium))
              Spacer(minLength: 0)
            }
            .contentShape(.rect)
          }
          ForEach(playlists.all?.filter { !$0.isReadOnly } ?? []) { list in
            Button {
              dismiss()
              actions.add(songs, to: list)
            } label: {
              PlaylistLabel(list: list)
            }
          }
        }
        .buttonStyle(.plain)
        .bareRow()
      }
      .bareList()
      .navigationTitle("Add to playlist")
      .navigationBarTitleDisplayMode(.inline)
      .toolbar {
        ToolbarItem(placement: .cancellationAction) {
          Button("Cancel", image: .cancel01) { dismiss() }.tint(.primary)
        }
      }
      .naming($naming) { dismiss() }
    }
    .presentationDetents([.medium, .large])
    .task { await playlists.open() }
  }
}

private struct MessageView: View {
  @Environment(Actions.self) private var actions
  @Environment(\.accessibilityVoiceOverEnabled) private var isSpoken
  @Environment(\.accent) private var accent

  var body: some View {
    ZStack {
      if let message = actions.message {
        HStack(spacing: 14) {
          Text(message.text).lineLimit(2)
          if let button = message.button {
            Button(button) {
              actions.close(message)
              message.act()
            }
            .font(.loom(.subheadline, .semibold))
            .foregroundStyle(accent.color)
            .frame(minHeight: 44)
          }
        }
        .font(.loom(.subheadline))
        .buttonStyle(.plain)
        .padding(.horizontal, 18)
        .frame(minHeight: 48)
        .glassEffect(.regular.tint(.surface.opacity(0.7)), in: .capsule)
        .padding(.horizontal, 20)
        .padding(.bottom, 10)
        .transition(.move(edge: .bottom).combined(with: .opacity))
        .id(message.id)
        .task(id: message.id) {
          // Whoever cannot see it needs longer to get to its button.
          try? await Task.sleep(for: .seconds(isSpoken ? 15 : message.button == nil ? 2.5 : 5))
          if !Task.isCancelled { actions.close(message) }
        }
      }
    }
    .animation(.easeOut(duration: 0.2), value: actions.message?.id)
  }
}
