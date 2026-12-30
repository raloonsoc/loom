import SwiftUI

struct SignInView: View {
  private enum Field { case address, user, password }

  let isFirst: Bool
  @State private var form: SignInForm
  @FocusState private var focus: Field?
  @Environment(\.dismiss) private var dismiss
  @Environment(\.accent) private var accent
  @Environment(\.openURL) private var openURL
  @Environment(\.scenePhase) private var phase

  init(accounts: Accounts, isFirst: Bool) {
    self.isFirst = isFirst
    _form = State(initialValue: SignInForm(accounts: accounts))
  }

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 18) {
        heading
        address
        field("Username", .user) {
          TextField("Username", text: $form.user, prompt: Text(verbatim: ""))
            .textContentType(.username)
            .onSubmit { focus = .password }
        }
        field("Password", .password) {
          SecureField("Password", text: $form.password, prompt: Text(verbatim: ""))
            .textContentType(.password)
            .submitLabel(.go)
            .onSubmit(connect)
        }
        problem
        button
      }
      .textInputAutocapitalization(.never)
      .autocorrectionDisabled()
      .submitLabel(.next)
      .padding(24)
    }
    .defaultScrollAnchor(isFirst ? .center : .top, for: .alignment)
    .scrollBounceBehavior(.basedOnSize)
    .scrollDismissesKeyboard(.interactively)
    .background(Color.page)
    .disabled(form.isBusy)
    .onChange(of: phase) {
      if phase == .active { Task { if await form.cameBack() { dismiss() } } }
    }
  }

  private var heading: some View {
    VStack(alignment: .leading, spacing: 10) {
      Image(.logo).resizable().frame(width: 56, height: 56).accessibilityHidden(true)
      Text(isFirst ? "Welcome to Loom" : "Add a server").font(.loom(.largeTitle, .bold))
        .accessibilityAddTraits(.isHeader)
      Text("Connect to your Subsonic or OpenSubsonic server.").foregroundStyle(Color.muted)
    }
    .padding(.bottom, 6)
  }

  private var address: some View {
    VStack(alignment: .leading, spacing: 8) {
      field("Server address", .address) {
        TextField(
          "Server address", text: $form.address, prompt: Text(verbatim: "music.example.com")
        )
        .keyboardType(.URL)
        .textContentType(.URL)
        .onSubmit { focus = .user }
      }
      if form.isUnencrypted {
        Text("This connection isn't encrypted. Use it only at home or over a VPN.")
          .font(.loom(.footnote))
          .foregroundStyle(Color.muted)
      }
    }
  }

  @ViewBuilder private var problem: some View {
    if let problem = form.problem {
      VStack(alignment: .leading, spacing: 8) {
        Text(problem).font(.loom(.subheadline, .medium))
          .foregroundStyle(Color.danger)
        if form.needsPermission {
          Button("Open Settings") {
            if let settings = URL(string: UIApplication.openSettingsURLString) { openURL(settings) }
          }
          .font(.loom(.subheadline, .semibold))
        }
      }
    }
  }

  private var button: some View {
    Button(action: connect) {
      Text(form.isBusy ? "Connecting…" : "Connect")
        .font(.loom(.headline, .semibold))
        .foregroundStyle(form.isReady ? Color.page : Color.muted)
        .frame(maxWidth: .infinity, minHeight: 34)
    }
    .buttonStyle(.glassProminent)
    .tint(form.isReady ? .primary : .surface)
    .disabled(!form.isReady)
    .padding(.top, 6)
  }

  private func field(
    _ label: LocalizedStringKey, _ field: Field, @ViewBuilder input: () -> some View
  ) -> some View {
    VStack(alignment: .leading, spacing: 6) {
      Text(label).font(.loom(.footnote, .semibold)).foregroundStyle(Color.muted)
        .accessibilityHidden(true)
      input()
        .accessibilityLabel(label)
        .focused($focus, equals: field)
        .padding(14)
        .background(Color.surface, in: .rect(cornerRadius: 14))
        .overlay {
          RoundedRectangle(cornerRadius: 14)
            .strokeBorder(focus == field ? accent.color : Color.muted.opacity(0.6))
        }
        .contentShape(.rect)
        .onTapGesture { focus = field }
    }
  }

  private func connect() {
    focus = nil
    Task {
      if await form.connect() {
        dismiss()
      } else {
        form.problem.map { AccessibilityNotification.Announcement($0).post() }
      }
    }
  }
}

#Preview {
  SignInView(accounts: Accounts(), isFirst: true)
}
