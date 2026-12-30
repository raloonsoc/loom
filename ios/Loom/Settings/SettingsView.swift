import SwiftUI

struct SettingsView: View {
  @Environment(\.accent) private var accent
  @Environment(Accounts.self) private var accounts
  @Environment(Downloads.self) private var downloads
  @Environment(Playlists.self) private var playlists
  @Environment(Settings.self) private var settings
  @State private var leaving: Account?
  @State private var problem: String?

  var body: some View {
    @Bindable var settings = settings
    List {
      Section {
        NavigationLink(value: Page.statistics) {
          SettingLabel("Statistics", note: "What you listen to in Loom", icon: .clock01)
        }
        NavigationLink(value: Page.notInterested) {
          SettingLabel(
            "Not interested", note: "Songs that Made for you leaves out", icon: .notInterested)
        }
      }
      .listRowBackground(Color.surface)
      Section("Playback") {
        // With its note, the label of a picker leaves no room for the value at its side.
        HStack {
          SettingLabel("Crossfade", note: "Overlaps the end of a song with the next one")
          Spacer()
          Picker("Crossfade", selection: $settings.crossfade) {
            Text("Off").tag(0)
            ForEach(1..<13) { Text("\($0) s").tag($0) }
          }
          .labelsHidden()
          .fixedSize()
        }
        Toggle(isOn: $settings.balancesShuffle) {
          SettingLabel(
            "Balanced shuffle", note: "Spreads artists out and leaves recent songs for later")
        }
        Toggle(isOn: $settings.levelsVolume) {
          SettingLabel(
            "Level volume", note: "Works if your server sends each song's loudness")
        }
      }
      .listRowBackground(Color.surface)
      Section("When the connection drops") {
        Picker("Keep trying for", selection: $settings.patience) {
          ForEach([5, 10, 15, 30, 60], id: \.self) { Text("\($0) s") }
        }
        Toggle(isOn: $settings.skipsWhenOffline) {
          SettingLabel(
            "Then skip to the next song", note: "Only if it's already on this iPhone")
        }
      }
      .listRowBackground(Color.surface)
      Section {
        quality("On Wi-Fi", $settings.wifiQuality)
        quality("On mobile data", $settings.mobileQuality)
      } header: {
        Text("Streaming quality")
      } footer: {
        Text(
          "Changes from the next song on. Lower quality needs a server that converts audio.")
      }
      .listRowBackground(Color.surface)
      Section("Downloads") {
        Toggle(isOn: $settings.downloadsOnMobile) {
          SettingLabel("Use mobile data", note: "When off, downloads wait for Wi-Fi")
        }
        Toggle(isOn: $settings.updatesDownloads) {
          SettingLabel(
            "Keep playlists up to date", note: "New songs download on their own")
        }
      }
      .listRowBackground(Color.surface)
      Section("Appearance") {
        Picker("Appearance", selection: $settings.appearance) {
          ForEach(Settings.Appearance.allCases, id: \.self) { Text($0.rawValue.capitalized) }
        }
        .pickerStyle(.segmented)
      }
      .listRowBackground(Color.surface)
      Section("Servers") {
        ForEach(accounts.all) { account in row(account) }
        NavigationLink {
          SignInView(accounts: accounts, isFirst: false)
        } label: {
          Label("Add a server", icon: .add01)
        }
      }
      .listRowBackground(Color.surface)
    }
    .onChange(of: settings.downloadsOnMobile) { Task { await downloads.mobileDataChanged() } }
    .onChange(of: settings.updatesDownloads) { Task { await downloads.catchUp(playlists) } }
    .scrollContentBackground(.hidden)
    .background(Color.page)
    .navigationTitle("Settings")
    .alert("Sign out?", isPresented: isLeaving, presenting: leaving) { account in
      Button("Sign out", role: .destructive) { change { try await accounts.remove(account) } }
      Button("Cancel", role: .cancel) {}
    } message: { account in
      Text(
        "Downloads and statistics for \(account.user) on \(account.host) will be deleted from this iPhone."
      )
    }
    .alert(problem ?? "", isPresented: hasProblem) {}
  }

  private func quality(_ title: String, _ chosen: Binding<Int>) -> some View {
    Picker(title, selection: chosen) {
      Text("Original").tag(0)
      ForEach([320, 256, 192, 128, 96], id: \.self) { Text("\($0) kbps").tag($0) }
    }
  }

  private var isLeaving: Binding<Bool> {
    Binding(get: { leaving != nil }, set: { if !$0 { leaving = nil } })
  }

  private var hasProblem: Binding<Bool> {
    Binding(get: { problem != nil }, set: { if !$0 { problem = nil } })
  }

  private func row(_ account: Account) -> some View {
    let isCurrent = account.id == accounts.current?.id
    return HStack {
      Button {
        if !isCurrent { change { try await accounts.select(account) } }
      } label: {
        HStack {
          VStack(alignment: .leading) {
            Text(account.host).foregroundStyle(Color.primary)
            Text(account.user).font(.loom(.subheadline)).foregroundStyle(Color.muted)
          }
          Spacer()
          if isCurrent { Icon(.tick02).foregroundStyle(accent.color) }
        }
        .contentShape(.rect)
      }
      .accessibilityAddTraits(isCurrent ? .isSelected : [])
      Button("Sign out of \(account.host)", image: .delete02) {
        leaving = account
      }
      .labelStyle(.iconOnly)
      .foregroundStyle(Color.muted)
      .frame(minWidth: 44, minHeight: 44)
    }
    // Otherwise the whole row would press both.
    .buttonStyle(.borderless)
  }

  private func change(_ action: @escaping () async throws -> Void) {
    Task {
      do { try await action() } catch { problem = error.friendly }
    }
  }
}

private struct SettingLabel: View {
  let title: String
  let note: String
  let icon: ImageResource?

  init(_ title: String, note: String, icon: ImageResource? = nil) {
    self.title = title
    self.note = note
    self.icon = icon
  }

  var body: some View {
    if let icon {
      Label {
        text
      } icon: {
        Icon(icon).foregroundStyle(Color.muted)
      }
    } else {
      text
    }
  }

  private var text: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(title)
      Text(note).font(.loom(.footnote)).foregroundStyle(Color.muted)
    }
  }
}
