import SwiftUI

/// You: your profile card, status, settings, accounts, bots, updates and signing out.
struct YouView: View {
    @EnvironmentObject var store: Store
    @EnvironmentObject var session: Session
    @EnvironmentObject var router: Router
    @State private var checking = false
    @State private var signOut = false

    var version: String { JaceSocialHost.appVersion }

    var body: some View {
        List {
            if let m = store.me {
                Section {
                    VStack(alignment: .leading, spacing: 6) {
                        ZStack(alignment: .bottomLeading) {
                            AsyncImage(url: m.banner_url.flatMap(URL.init(string:))) { $0.resizable().scaledToFill() } placeholder: {
                                LinearGradient(colors: [hex(m.accent_color, JaceColor.green), JaceColor.purple.opacity(0.8)], startPoint: .topLeading, endPoint: .bottomTrailing)
                            }
                            .frame(height: 110).frame(maxWidth: .infinity).clipped()
                            Avatar(person: m.asPerson, size: 78)
                                .padding(4).background(Circle().fill(.thinMaterial))
                                .offset(x: 14, y: 40)
                        }
                        .padding(.bottom, 40)
                        VStack(alignment: .leading, spacing: 4) {
                            Text(m.shownName).font(.title2.bold())
                            Text([(m.handle ?? m.jace_name).map { "@\($0)" }, m.minecraft_name.map { "⛏ \($0)" }, m.pronouns].compactMap { $0 }.joined(separator: " · "))
                                .font(.footnote).foregroundStyle(JaceColor.muted)
                            let custom = [m.status_emoji, m.custom_status].compactMap { $0 }.joined(separator: " ")
                            if !custom.isEmpty {
                                Text(custom).font(.subheadline).padding(.horizontal, 12).padding(.vertical, 6).jaceGlassCapsule().padding(.top, 4)
                            }
                        }
                        .padding(.horizontal, 16).padding(.bottom, 16)
                    }
                    .clipShape(RoundedRectangle(cornerRadius: 26, style: .continuous))
                    .jaceGlassCard(26)
                    .listRowInsets(EdgeInsets())
                    .listRowBackground(Color.clear)
                    .onTapGesture { router.go(.settings("profile")) }
                    .accessibilityAddTraits(.isButton)
                }
            }
            Section {
                row("My profile", "person", .settings("profile"))
                row("Status: \(statusLabel(store.me?.status ?? "online"))", "circle.fill", .settings("status"))
            }
            Section {
                row("Appearance", "paintpalette", .settings("appearance"))
                row("Notifications", "bell", .settings("notifications"))
                row("Links & privacy", "link", .settings("links"))
                row("Advanced", "gearshape", .settings("advanced"))
            }
            Section {
                row(store.me?.is_bot == true ? "Switch accounts" : "Accounts", "arrow.left.arrow.right", .settings("accounts"))
                if store.me?.is_bot != true {
                    row("My bots", "cpu", .bots)
                    row("Welcome tour", "hand.wave", .welcome)
                }
            }
            if session.host.showsAppUpdates {
            Section {
                Text("Jace Social \(version)").foregroundStyle(JaceColor.muted)
                if let u = store.update {
                    Button("Update to \(u.version)") { store.openUpdater(page: u.page) }
                } else {
                    Button(checking ? "Checking…" : "Check for updates") {
                        checking = true
                        Task { if let msg = await store.checkUpdate() { store.show(msg) }; checking = false }
                    }
                    .disabled(checking)
                }
                Button("Get updates in AltStore / SideStore") { store.openUpdater() }
                Text("Adds the Jace Social source, so new versions show up there as updates.").font(.footnote).foregroundStyle(JaceColor.muted)
                ToggleRow(label: "Check for updates on startup", isOn: store.autoUpdate) { store.autoUpdate = $0; store.objectWillChange.send() }
            }
            .rowBg()
            }
            Section {
                Button("Sign out of Jace Social", role: .destructive) { signOut = true }
            }
            .rowBg()
        }
        .jaceList()
        .navigationTitle("You")
        .confirmationDialog("Sign out?", isPresented: $signOut, titleVisibility: .visible) {
            Button("Sign out", role: .destructive) { Task { store.stop(); await session.signOut() } }
        } message: { Text("You can sign back in with Jace or Minecraft.") }
    }

    func row(_ label: String, _ icon: String, _ r: Route) -> some View {
        NavigationLink(value: r) { Label(label, systemImage: icon) }.rowBg()
    }
}
