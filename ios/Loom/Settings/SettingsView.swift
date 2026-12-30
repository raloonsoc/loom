import SwiftUI

struct SettingsView: View {
  @Environment(Accounts.self) private var accounts
  @State private var leaving: Account?
  @State private var problem: String?

  var body: some View {
    List {
      Section("Servers") {
        ForEach(accounts.all) { account in row(account) }
        NavigationLink {
          SignInView(accounts: accounts, isFirst: false)
        } label: {
          Label("Add a server", systemImage: "plus")
        }
      }
      .listRowBackground(Color.surface)
    }
    .scrollContentBackground(.hidden)
    .background(Color.page)
    .navigationTitle("Settings")
    .alert("Sign out?", isPresented: isLeaving, presenting: leaving) { account in
      Button("Sign out", role: .destructive) { change { try await accounts.remove(account) } }
      Button("Cancel", role: .cancel) {}
    } message: { account in
      Text("You'll need the password of \(account.user) on \(account.host) to come back.")
    }
    .alert(problem ?? "", isPresented: hasProblem) {}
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
            Text(account.user).font(.subheadline).foregroundStyle(Color.muted)
          }
          Spacer()
          if isCurrent { Image(systemName: "checkmark").foregroundStyle(Color.accentColor) }
        }
        .contentShape(.rect)
      }
      .accessibilityAddTraits(isCurrent ? .isSelected : [])
      Button("Sign out of \(account.host)", systemImage: "rectangle.portrait.and.arrow.right") {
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
