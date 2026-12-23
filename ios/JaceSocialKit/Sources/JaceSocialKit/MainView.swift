import SwiftUI

/// Signed in: tabs for chats, servers and you, with everything else opening on top. A call shows
/// over everything; a voice room keeps a bar at the bottom.
struct MainView: View {
    @EnvironmentObject var session: Session
    @StateObject private var store: Store
    @StateObject private var router = Router()
    @Environment(\.colorScheme) private var scheme
    @State private var callShown = true
    @State private var welcome = false
    let links: String?

    init(session: Session, links: String? = nil) {
        _store = StateObject(wrappedValue: Store(session: session))
        self.links = links
    }

    var body: some View {
        let lookKey = JaceColor.apply(store.me?.settings, systemDark: scheme == .dark)
        ZStack(alignment: .bottom) {
            TabView(selection: $router.tab) {
                NavigationStack(path: $router.paths[0]) { ChatsView().navigationDestination(for: Route.self) { screen($0) } }
                    .tabItem { Label("Chats", systemImage: "bubble.left.and.bubble.right") }.tag(0)
                NavigationStack(path: $router.paths[1]) { ServersView().navigationDestination(for: Route.self) { screen($0) } }
                    .tabItem { Label("Servers", systemImage: "server.rack") }.tag(1)
                NavigationStack(path: $router.paths[2]) { YouView().navigationDestination(for: Route.self) { screen($0) } }
                    .tabItem { Label("You", systemImage: "person.crop.circle") }.tag(2)
            }
            // floating over the tab bar: an ongoing call or voice room, and short messages
            GlassGroup(spacing: 8) {
                VStack(spacing: 8) {
                    if store.calls.info.state != "idle" && !callShown {
                        ActiveBar(icon: "phone.fill", text: "\(store.calls.info.state == "in-call" ? "In a call with" : "Calling") \(store.calls.info.peerName)") { callShown = true }
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                    }
                    if let room = store.voice.state.channelId, !room.isEmpty {
                        ActiveBar(icon: "speaker.wave.2.fill", text: "In \(store.voice.state.channelName)") { router.go(.voice) }
                            .transition(.move(edge: .bottom).combined(with: .opacity))
                    }
                    if let t = store.toast {
                        Text(t).font(.subheadline.weight(.medium)).multilineTextAlignment(.center)
                            .padding(.horizontal, 18).padding(.vertical, 12)
                            .foregroundStyle(JaceColor.text)
                            .jaceGlassCapsule(interactive: true)
                            .onTapGesture { store.toast = nil }
                            .transition(.scale(scale: 0.85).combined(with: .opacity))
                    }
                }
            }
            .padding(.bottom, Self.tabBarClearance)
            .animation(.spring(response: 0.4, dampingFraction: 0.8), value: store.toast)
            .animation(.spring(response: 0.4, dampingFraction: 0.8), value: store.calls.info.state)
            .animation(.spring(response: 0.4, dampingFraction: 0.8), value: store.voice.state.channelId)
        }
        .id(lookKey)
        .environmentObject(store)
        .environmentObject(router)
        .preferredColorScheme(JaceColor.light ? .light : .dark)
        .tint(JaceColor.green)
        .dynamicTypeSize(dynamicSize(store.me?.settings?.font_scale))
        .fullScreenCover(isPresented: Binding(get: { store.calls.info.state != "idle" && callShown }, set: { if !$0 { callShown = false } })) {
            CallView(minimize: { callShown = false }).environmentObject(store).environmentObject(router)
        }
        .onChange(of: store.calls.info.state) { s in if s == "ringing" || s == "calling" { callShown = true } }
        .sheet(isPresented: $welcome) { NavigationStack { WelcomeView() }.environmentObject(store).environmentObject(router) }
        .alert(store.askUpdate.map { "Update to Jace Social \($0.version)?" } ?? "", isPresented: Binding(get: { store.askUpdate != nil }, set: { if !$0 { store.askUpdate = nil } }),
               presenting: store.askUpdate) { r in
            Button("Update now") { store.openUpdater(page: r.page) }
            Button("Later", role: .cancel) {}
        } message: { r in Text("It updates in AltStore or SideStore: open Jace Social there and tap Update.\n\n\((r.notes ?? "").prefix(600))") }
        .alert("Leaving Jace Social", isPresented: Binding(get: { store.pendingLink.map { !trusted($0) } ?? false }, set: { if !$0 { store.pendingLink = nil } }),
               presenting: store.pendingLink) { url in
            Button("Open link") { UIApplication.shared.open(url) }
            Button("Trust \(url.host ?? "")") {
                let list = store.me?.prefs.trusted_domains ?? []
                store.saveSettings(["trusted_domains": Array(Set(list + [host(url)]))])
                UIApplication.shared.open(url)
            }
            Button("Cancel", role: .cancel) {}
        } message: { url in Text("This link goes to \(host(url))\n\n\(url.absoluteString.prefix(300))") }
        .onChange(of: store.pendingLink) { u in
            // trusted sites (and ours) open without asking
            if let u, trusted(u) { store.pendingLink = nil; UIApplication.shared.open(u) }
        }
        .task {
            await store.start()
            if store.me?.onboarded == false && store.me?.is_bot != true { welcome = true }
            if let l = links { openLink(l) }
            // test builds: -jaceOpen dm:<uuid>:<title>, ch:<id>:<title> or server:<id>:<name> opens that (CI screenshots)
            #if DEBUG
            if store.session.host.allowsTestArguments, let open = UserDefaults.standard.string(forKey: "jaceOpen") {
                let parts = open.split(separator: ":", maxSplits: 2).map(String.init)
                if parts.count == 3 {
                    switch parts[0] {
                    case "server": router.open(tab: 1, .server(parts[1], parts[2]))
                    case "dm": router.go(.chat(.direct(parts[1]), parts[2]))
                    case "you": router.open(tab: 2, .settings(parts[1]))
                    case "profile": router.go(.profile(parts[1], nil))
                    case "serversettings": router.open(tab: 1, .serverSettings(parts[1]))
                    case "bots": router.open(tab: 2, .bots)
                    default: router.go(.chat(.channel(parts[1]), parts[2]))
                    }
                }
            }
            #endif
        }
        .onOpenURL { openLink($0.absoluteString) }
        .onDisappear { store.stop() }
    }

    /// Room for the tab bar under the floating bars (iOS 26's floating tab bar is taller).
    static var tabBarClearance: CGFloat {
        if #available(iOS 26.0, *) { return 70 }
        return 58
    }

    private func host(_ u: URL) -> String { (u.host ?? "").lowercased().replacingOccurrences(of: "www.", with: "") }

    private func trusted(_ u: URL) -> Bool {
        let s = store.me?.prefs
        let h = host(u)
        return s?.link_warning == false || h == "social.jace.company" || (s?.trusted_domains ?? []).contains { h == $0 || h.hasSuffix("." + $0) }
    }

    /// jacesocial://invite/<code> or https://social.jace.company/invite/<code>
    private func openLink(_ l: String) {
        guard let r = l.range(of: "(?:jacesocial://invite/|https://jace-social\\.vercel\\.app/invite/)([A-Za-z0-9_-]+)", options: .regularExpression) else { return }
        router.open(tab: 1, .invite(inviteCode(String(l[r]))))
    }

    @ViewBuilder
    private func screen(_ r: Route) -> some View {
        switch r {
        case .chat(let t, let title): ChatView(target: t, title: title)
        case .server(let id, let name): ServerView(id: id, title: name)
        case .profile(let uuid, let server): ProfileView(uuid: uuid, serverId: server)
        case .serverSettings(let id): ServerSettingsView(id: id)
        case .channelSettings(let s, let c): ChannelSettingsView(serverId: s, channelId: c)
        case .group(let id): GroupSettingsView(id: id)
        case .newGroup: NewGroupView()
        case .addServer(let code): AddServerView(code: code)
        case .invite(let code): InviteView(code: code)
        case .settings(let tab): SettingsView(tab: tab)
        case .bots: BotsView()
        case .botCode(let id): BotCodeView(id: id)
        case .botBlocks(let id): BotBlocksView(id: id)
        case .botActivity(let id, let server): BotActivityView(id: id, server: server)
        case .voice: VoiceRoomView()
        case .welcome: WelcomeView()
        case .polyplus: PolyPlusView()
        case .polyChat(let id, let title): PolyChatView(id: id, title: title)
        case .findPeople: FindPeopleView()
        }
    }
}

/// A floating glass bar: an ongoing call or voice room. Tap to go back to it.
struct ActiveBar: View {
    let icon: String
    let text: String
    let tap: () -> Void
    @State private var pulse = false
    var body: some View {
        Button(action: tap) {
            HStack(spacing: 10) {
                Image(systemName: icon)
                    .foregroundStyle(JaceColor.onGreen)
                    .frame(width: 30, height: 30)
                    .background(JaceColor.green, in: Circle())
                    .scaleEffect(pulse ? 1.08 : 1)
                    .animation(.easeInOut(duration: 1).repeatForever(autoreverses: true), value: pulse)
                Text(text).font(.subheadline.weight(.semibold)).lineLimit(1).foregroundStyle(JaceColor.text)
                Spacer(minLength: 8)
                Text("Open").font(.subheadline.weight(.semibold)).foregroundStyle(JaceColor.green)
            }
            .padding(.leading, 8).padding(.trailing, 16).padding(.vertical, 8)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .jaceGlassCapsule(tint: JaceColor.green.opacity(0.18), interactive: true)
        .padding(.horizontal, 14)
        .onAppear { DispatchQueue.main.async { pulse = true } }
    }
}

/// Friends who are online now, as a row of avatars (tap one to message them).
struct OnlineStrip: View {
    let people: [Person]
    @EnvironmentObject var router: Router
    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 14) {
                ForEach(people) { p in
                    Button { router.go(.chat(.direct(p.uuid), p.shownName)) } label: {
                        VStack(spacing: 6) {
                            Avatar(person: p, size: 54)
                                .padding(3)
                                .overlay(Circle().stroke(LinearGradient(colors: [JaceColor.green, JaceColor.purple], startPoint: .topLeading, endPoint: .bottomTrailing), lineWidth: 2))
                            Text(p.shownName).font(.caption2).lineLimit(1).foregroundStyle(JaceColor.text).frame(width: 64)
                        }
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Message \(p.shownName)")
                }
            }
            .padding(.horizontal, 16).padding(.vertical, 6)
        }
    }
}

/// Your conversations: friend requests, group chats and friends (direct messages), unread first.
struct ChatsView: View {
    @EnvironmentObject var store: Store
    @EnvironmentObject var router: Router
    @State private var adding = false
    @State private var removing: Person?

    var body: some View {
        let muted = store.me?.prefs.muted ?? []
        List {
            if let e = store.error { Text(e).foregroundStyle(JaceColor.red).rowBg() }
            let online = (store.friends?.friends ?? []).filter(\.online)
            if !online.isEmpty {
                Section {
                    OnlineStrip(people: online.sorted { $0.shownName.lowercased() < $1.shownName.lowercased() })
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                } header: { Text("Online now") }
            }
            // Poly+ chats (Polyfrost's), linked in the desktop app: PolyPlusViews.swift
            NavigationLink(value: Route.polyplus) {
                HStack(spacing: 12) {
                    Text("P+").bold().foregroundStyle(JaceColor.green).frame(width: 44, height: 44).jaceGlass(Circle())
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Poly+").fontWeight(.semibold)
                        Text("Your Poly+ friends and chats").font(.footnote).foregroundStyle(JaceColor.muted)
                    }
                }
            }
            .rowBg()
            if let f = store.friends {
                if !f.incoming.isEmpty {
                    Section("Friend requests — \(f.incoming.count)") {
                        ForEach(f.incoming) { p in
                            HStack {
                                PersonRow(person: p, line: "Wants to be friends")
                                Button { store.friendAction { try await $0.respondFriend(p.uuid, accept: true) } } label: {
                                    Image(systemName: "checkmark.circle.fill").font(.title2).foregroundStyle(JaceColor.green)
                                }
                                .accessibilityLabel("Accept")
                                Button { store.friendAction { try await $0.respondFriend(p.uuid, accept: false) } } label: {
                                    Image(systemName: "xmark.circle.fill").font(.title2).foregroundStyle(JaceColor.muted)
                                }
                                .accessibilityLabel("Decline")
                            }
                            .buttonStyle(.borderless)
                            .rowBg()
                        }
                    }
                }
                if !f.outgoing.isEmpty {
                    Section("Sent requests — \(f.outgoing.count)") {
                        ForEach(f.outgoing) { p in
                            HStack {
                                PersonRow(person: p, line: "Waiting for them to accept")
                                Button("Cancel") { store.friendAction { try await $0.removeFriend(p.uuid) } }
                                    .foregroundStyle(JaceColor.muted)
                            }
                            .buttonStyle(.borderless)
                            .rowBg()
                        }
                    }
                }
                if !store.groups.isEmpty {
                    Section("Group chats") {
                        ForEach(store.groups) { g in
                            NavigationLink(value: Route.chat(.channel(g.id), g.name)) { GroupRow(group: g, muted: muted.contains(g.id)) }
                                .rowBg()
                                .contextMenu {
                                    Button { router.go(.group(g.id)) } label: { Label("Group settings", systemImage: "gear") }
                                    Button { toggleMute(g.id) } label: { Label(muted.contains(g.id) ? "Unmute" : "Mute", systemImage: "bell.slash") }
                                }
                        }
                    }
                }
                Section("Direct messages") {
                    if let j = f.jace {          // the official Jace bot: help, and a person when you ask for one
                        NavigationLink(value: Route.chat(.direct(j.uuid), "Jace")) {
                            PersonRow(person: j, line: (j.unread ?? 0) > 0 ? "New message" : "Ask me anything about Jace Social")
                        }
                        .rowBg()
                    }
                    ForEach((f.others ?? []).sorted(by: dmOrder)) { p in
                        NavigationLink(value: Route.chat(.direct(p.uuid), p.shownName)) { PersonRow(person: p, line: "Not a friend") }
                            .rowBg()
                    }
                    ForEach(f.friends.sorted(by: dmOrder)) { p in
                        NavigationLink(value: Route.chat(.direct(p.uuid), p.shownName)) {
                            PersonRow(person: p, line: p.online ? describe(p) : "Offline")
                        }
                        .rowBg()
                        .contextMenu {
                            Button { router.go(.profile(p.uuid, nil)) } label: { Label("Profile", systemImage: "person") }
                            Button { store.calls.call(p.uuid, name: p.shownName) } label: { Label("Call", systemImage: "phone") }
                            Button { toggleMute(p.uuid) } label: { Label(muted.contains(p.uuid) ? "Unmute" : "Mute", systemImage: "bell.slash") }
                            Button(role: .destructive) { removing = p } label: { Label("Remove friend", systemImage: "person.badge.minus") }
                        }
                    }
                }
            } else {
                HStack { ProgressView(); Text("Loading…").foregroundStyle(JaceColor.muted) }.rowBg()
            }
        }
        .jaceList()
        .jaceSoftEdges()
        .animation(.jaceSmooth, value: store.friends?.friends.map(\.uuid))
        .navigationTitle("Chats")
        .refreshable { await store.refreshAll() }
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                Button { router.go(.findPeople) } label: { Image(systemName: "magnifyingglass") }.accessibilityLabel("Find people")
                Button { router.go(.newGroup) } label: { Image(systemName: "person.3") }.accessibilityLabel("New group chat")
                Button { adding = true } label: { Image(systemName: "person.badge.plus") }.accessibilityLabel("Add friend")
            }
        }
        .sheet(isPresented: $adding) { AddFriendView().environmentObject(store) }
        .confirmationDialog("Remove \(removing?.shownName ?? "")?", isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                            titleVisibility: .visible, presenting: removing) { p in
            Button("Remove friend", role: .destructive) { store.friendAction { try await $0.removeFriend(p.uuid) } }
        } message: { _ in Text("You won't be friends any more. Your messages stay.") }
    }

    func toggleMute(_ id: String) {
        let muted = store.me?.prefs.muted ?? []
        store.saveSettings(["muted": muted.contains(id) ? muted.filter { $0 != id } : muted + [id]])
    }

    func dmOrder(_ a: Person, _ b: Person) -> Bool {
        if (a.unread ?? 0) != (b.unread ?? 0) { return (a.unread ?? 0) > (b.unread ?? 0) }
        if a.online != b.online { return a.online }
        return a.shownName.lowercased() < b.shownName.lowercased()
    }
}

/// Send a friend request by Minecraft or Jace name.
struct AddFriendView: View {
    @EnvironmentObject var store: Store
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var busy = false
    @State private var result: String?
    @State private var failed = false
    @FocusState private var focused: Bool

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField("Username", text: $name)
                        .textInputAutocapitalization(.never).autocorrectionDisabled()
                        .focused($focused).submitLabel(.send).onSubmit { Task { await send() } }
                        .onChange(of: name) { _ in result = nil }
                } footer: { Text("Their @handle, or their Minecraft username.") }
                if let r = result { Text(r).foregroundStyle(failed ? JaceColor.red : JaceColor.green) }
            }
            .navigationTitle("Add a friend")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Done") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Send") { Task { await send() } }.disabled(name.trimmingCharacters(in: .whitespaces).isEmpty || busy)
                }
            }
            .onAppear { focused = true }
        }
        .presentationDetents([.medium])
    }

    func send() async {
        let n = name.trimmingCharacters(in: .whitespaces)
        guard !n.isEmpty, !busy else { return }
        busy = true
        defer { busy = false }
        do {
            let status = try await store.session.api.addFriend(n)
            result = status == "accepted" ? "You're now friends with \(n)!" : "Friend request sent to \(n)."
            failed = false
            name = ""
            await store.refreshFriends()
        } catch {
            result = error.localizedDescription
            failed = true
        }
    }
}

struct GroupRow: View {
    let group: Group
    var muted = false
    var body: some View {
        HStack(spacing: 12) {
            IconPic(name: group.name, url: group.icon_url, size: 44, round: true)
            VStack(alignment: .leading, spacing: 2) {
                Text(group.name).fontWeight(.semibold).lineLimit(1)
                Text("\(group.members.count) members").font(.footnote).foregroundStyle(JaceColor.muted)
            }
            Spacer()
            if muted { Image(systemName: "bell.slash").foregroundStyle(JaceColor.muted) }
            if group.unread > 0 { UnreadBadge(n: group.unread) }
        }
    }
}

struct UnreadBadge: View {
    let n: Int
    var body: some View {
        Text("\(n)").font(.caption2.bold()).padding(.horizontal, 7).padding(.vertical, 2).background(JaceColor.red, in: Capsule())
    }
}

/// Your servers as glass cards; tap one to open it, or add one.
struct ServersView: View {
    @EnvironmentObject var store: Store
    @EnvironmentObject var router: Router
    private let columns = [GridItem(.adaptive(minimum: 150), spacing: 14)]

    var body: some View {
        ScrollView {
            if let e = store.error { Text(e).font(.footnote).foregroundStyle(JaceColor.red).padding(.horizontal) }
            LazyVGrid(columns: columns, spacing: 14) {
                ForEach(store.servers) { s in
                    NavigationLink(value: Route.server(s.id, s.name)) { ServerCard(server: s) }
                        .buttonStyle(.plain)
                        .contextMenu {
                            Button { router.go(.serverSettings(s.id)) } label: { Label("Server settings", systemImage: "gear") }
                        }
                }
                Button { router.go(.addServer("")) } label: {
                    VStack(spacing: 10) {
                        Image(systemName: "plus").font(.title2.weight(.semibold)).foregroundStyle(JaceColor.green)
                            .frame(width: 52, height: 52).jaceGlass(Circle())
                        Text(store.servers.isEmpty ? "Make or join a server" : "Add a server").font(.subheadline.weight(.semibold))
                            .foregroundStyle(JaceColor.text).multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity, minHeight: 150)
                    .overlay(RoundedRectangle(cornerRadius: 24, style: .continuous)
                        .strokeBorder(JaceColor.muted.opacity(0.5), style: StrokeStyle(lineWidth: 1.2, dash: [6, 5])))
                    .contentShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
                }
                .buttonStyle(.plain)
            }
            .padding(16)
            .animation(.jaceSmooth, value: store.servers)
            if store.servers.isEmpty {
                Text("Servers are communities with channels, voice rooms and roles. Make one, or join one with an invite.")
                    .font(.footnote).foregroundStyle(JaceColor.muted).multilineTextAlignment(.center).padding(.horizontal, 32)
            }
        }
        .background(JaceBackdrop())
        .jaceSoftEdges()
        .navigationTitle("Servers")
        .refreshable { await store.refreshServers() }
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Button { router.go(.addServer("")) } label: { Image(systemName: "plus") }.accessibilityLabel("Add a server")
            }
        }
    }
}

/// One server: its icon, name and unread count on a glass card.
struct ServerCard: View {
    let server: ServerItem
    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .top) {
                IconPic(name: server.name, url: server.icon_url, size: 54)
                    .shadow(color: .black.opacity(0.2), radius: 6, y: 3)
                Spacer(minLength: 4)
                if server.unread > 0 { UnreadBadge(n: server.unread) }
            }
            Spacer(minLength: 0)
            Text(server.name).font(.headline).lineLimit(2).multilineTextAlignment(.leading).foregroundStyle(JaceColor.text)
            Text(server.unread > 0 ? "\(server.unread) new message\(server.unread == 1 ? "" : "s")" : "No new messages")
                .font(.caption).foregroundStyle(server.unread > 0 ? JaceColor.green : JaceColor.muted)
        }
        .padding(16)
        .frame(maxWidth: .infinity, minHeight: 150, alignment: .topLeading)
        .contentShape(RoundedRectangle(cornerRadius: 24, style: .continuous))
        .jaceGlassCard(24, interactive: true)
        .accessibilityElement(children: .combine)
    }
}
