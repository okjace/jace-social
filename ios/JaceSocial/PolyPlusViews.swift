import SwiftUI

// Poly+ (Polyfrost's friends and chat, the one in OneClient and Jace OneClient) inside Jace Social:
// the server talks to Poly+ (server/lib/polyplus.ts). Linking happens once in the desktop app,
// which proves the Minecraft account to Mojang itself; the phone only reads and answers.

struct PolyState: Codable { var linked = false; var available = false; var name: String?; var uuid: String? }
struct PolyPerson: Codable, Hashable { var uuid: String; var name = ""; var avatar_url: String? }
struct PolyFriend: Codable, Hashable, Identifiable { var uuid: String; var name = ""; var avatar_url: String?; var online = false; var best = false; var id: String { uuid } }
struct PolyRequest: Codable, Hashable, Identifiable { var id: Int; var uuid: String; var name = ""; var avatar_url: String? }
struct PolyFriends: Codable { var friends: [PolyFriend] = []; var incoming: [PolyRequest] = []; var outgoing: [PolyRequest] = [] }
struct PolyLast: Codable, Hashable { var content = ""; var sender = ""; var sender_name = ""; var sent_at = "" }
struct PolyChat: Codable, Hashable, Identifiable {
    var id: Int; var kind = "dm"; var name = ""; var avatar_url: String?; var members: [PolyPerson] = []; var unread = false; var last_message: PolyLast?
}
struct PolyChats: Codable { var chats: [PolyChat] = [] }
struct PolyMessage: Codable, Hashable, Identifiable {
    var id: Int64; var uuid: String; var name = ""; var avatar_url: String?; var content = ""; var sent_at = ""; var edited_at: String?
}
struct PolyMessages: Codable { var messages: [PolyMessage] = []; var me = "" }
struct PolyId: Codable { var id: Int }

private func face(_ uuid: String, _ name: String, _ url: String?, online: Bool = false) -> Person {
    Person(uuid: uuid, name: name, online: online, status: online ? "online" : "offline", avatar_url: url)
}

/// Poly+: your chats and friends there, or how to link it.
struct PolyPlusView: View {
    @EnvironmentObject var store: Store
    @EnvironmentObject var router: Router
    @State private var state: PolyState?
    @State private var chats: [PolyChat]?
    @State private var friends: PolyFriends?
    @State private var error: String?
    @State private var tab = 0
    @State private var unlinking = false

    var body: some View {
        List {
            if let s = state {
                if !s.linked { linkHelp(s) } else { linked(s) }
            } else {
                Text("Loading…").foregroundStyle(JaceColor.muted)
            }
        }
        .jaceList()
        .navigationTitle("Poly+")
        .refreshable { await load() }
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                Menu { Button("Unlink Poly+", role: .destructive) { unlinking = true } } label: { Image(systemName: "ellipsis.circle") }
                    .disabled(state?.linked != true)
            }
        }
        .confirmationDialog("Unlink Poly+?", isPresented: $unlinking, titleVisibility: .visible) {
            Button("Unlink", role: .destructive) {
                Task { if await store.act({ _ = try await $0.call("DELETE", "/polyplus") }) { state = PolyState(linked: false, available: true); chats = nil; friends = nil } }
            }
        } message: { Text("Jace Social forgets your Poly+ sign-in. Your Poly+ friends and chats stay on Poly+.") }
        .task {
            do { state = try await store.api.get("/polyplus") as PolyState } catch { self.error = error.localizedDescription; state = PolyState() }
            while state?.linked == true && !Task.isCancelled {
                await load()
                try? await Task.sleep(nanoseconds: 15_000_000_000)
            }
        }
    }

    @ViewBuilder func linkHelp(_ s: PolyState) -> some View {
        Section {
            Text("Poly+ is Polyfrost's friends and chat service, the one in OneClient and Jace OneClient. Link it to read your Poly+ chats here and answer them.")
            Text("Poly+ signs in with your Minecraft account, and Jace Social never takes your Microsoft or Minecraft sign-in onto its server. So link Poly+ once in the Jace Social desktop app (Poly+ in the sidebar, then Link Poly+): your computer proves your account to Mojang itself. After that your Poly+ chats show up here too.")
                .font(.footnote).foregroundStyle(JaceColor.muted)
            if !s.available { Text("Poly+ isn't turned on for Jace Social yet.").foregroundStyle(JaceColor.red) }
            SwiftUI.Link("Get the desktop app", destination: URL(string: "https://jace-social.vercel.app/#download")!)
        } header: { Text("Link Poly+") } footer: {
            Text("Poly+ is run by Polyfrost, not Jace Social: its terms and privacy policy cover what you send there.")
        }
        .rowBg()
    }

    @ViewBuilder func linked(_ s: PolyState) -> some View {
        Section {
            Picker("Show", selection: $tab) {
                Text("Chats").tag(0)
                Text((friends?.incoming.isEmpty ?? true) ? "Friends" : "Friends (\(friends!.incoming.count))").tag(1)
            }
            .pickerStyle(.segmented)
            if let e = error { Text(e).foregroundStyle(JaceColor.red) }
        } footer: { Text("Signed in to Poly+ as \(s.name ?? "you")") }
        .rowBg()
        if tab == 0 {
            Section {
                if chats == nil { Text("Loading your Poly+ chats…").foregroundStyle(JaceColor.muted) }
                if chats?.isEmpty == true { Text("No Poly+ chats yet. Message a friend from Friends.").foregroundStyle(JaceColor.muted) }
                ForEach(chats ?? []) { c in
                    NavigationLink(value: Route.polyChat(c.id, c.name)) {
                        HStack(spacing: 12) {
                            IconPic(name: c.name, url: c.avatar_url, size: 44, round: true)
                            VStack(alignment: .leading, spacing: 2) {
                                Text(c.name).fontWeight(c.unread ? .bold : .semibold).lineLimit(1)
                                Text(line(c)).font(.footnote).foregroundStyle(c.unread ? JaceColor.text : JaceColor.muted).lineLimit(1)
                            }
                            Spacer()
                            if c.unread { Circle().fill(JaceColor.green).frame(width: 10, height: 10) }
                        }
                    }
                    .rowBg()
                }
            }
        } else {
            if let f = friends, !f.incoming.isEmpty {
                Section("Friend requests — \(f.incoming.count)") {
                    ForEach(f.incoming) { r in
                        HStack {
                            PersonRow(person: face(r.uuid, r.name, r.avatar_url), line: "Wants to be friends on Poly+")
                            Button { answer(r, true) } label: { Image(systemName: "checkmark.circle.fill").font(.title2).foregroundStyle(JaceColor.green) }
                                .accessibilityLabel("Accept")
                            Button { answer(r, false) } label: { Image(systemName: "xmark.circle.fill").font(.title2).foregroundStyle(JaceColor.muted) }
                                .accessibilityLabel("Decline")
                        }
                        .buttonStyle(.borderless)
                        .rowBg()
                    }
                }
            }
            Section(friends.map { "Friends — \($0.friends.filter(\.online).count) online of \($0.friends.count)" } ?? "Friends") {
                if friends == nil { Text("Loading your Poly+ friends…").foregroundStyle(JaceColor.muted) }
                if friends?.friends.isEmpty == true { Text("No Poly+ friends yet. Add them in OneClient or Jace OneClient.").foregroundStyle(JaceColor.muted) }
                ForEach(friends?.friends ?? []) { p in
                    HStack {
                        PersonRow(person: face(p.uuid, p.name, p.avatar_url, online: p.online), line: (p.best ? "★ " : "") + (p.online ? "Online" : "Offline"))
                        Button("Message") { message(p) }
                    }
                    .buttonStyle(.borderless)
                    .rowBg()
                }
            }
            if let f = friends, !f.outgoing.isEmpty {
                Section("Sent — \(f.outgoing.count)") {
                    ForEach(f.outgoing) { r in PersonRow(person: face(r.uuid, r.name, r.avatar_url), line: "Waiting for them to accept").rowBg() }
                }
            }
        }
    }

    func line(_ c: PolyChat) -> String {
        if let l = c.last_message { return c.kind == "group" && !l.sender_name.isEmpty ? "\(l.sender_name): \(l.content)" : l.content }
        return c.kind == "group" ? "\(c.members.count) members" : "No messages yet"
    }

    func load() async {
        do { chats = (try await store.api.get("/polyplus/chats") as PolyChats).chats; error = nil }
        catch {
            self.error = error.localizedDescription
            if self.error?.contains("link Poly+ again") == true { state = PolyState(linked: false, available: true) }
        }
        if let f: PolyFriends = try? await store.api.get("/polyplus/friends") { friends = f }
    }

    func answer(_ r: PolyRequest, _ accept: Bool) {
        Task { if await store.act({ _ = try await $0.call("POST", "/polyplus/requests/\(r.id)", body: ["accept": accept]) }) { await load() } }
    }

    func message(_ p: PolyFriend) {
        Task {
            do {
                let r: PolyId = try await store.api.post("/polyplus/dm/\(p.uuid)")
                router.go(.polyChat(r.id, p.name))
            } catch { store.show(error.localizedDescription) }
        }
    }
}

/// One Poly+ conversation: its messages (checked every few seconds) and a reply box.
struct PolyChatView: View {
    @EnvironmentObject var store: Store
    let id: Int
    let title: String
    @State private var messages: [PolyMessage]?
    @State private var mine = ""
    @State private var text = ""
    @State private var sending = false
    @State private var error: String?
    @State private var lastRead: Int64 = 0

    var body: some View {
        VStack(spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        if let e = error { Text(e).foregroundStyle(JaceColor.red).padding() }
                        if messages == nil { Text("Loading…").foregroundStyle(JaceColor.muted).padding() }
                        if messages?.isEmpty == true { Text("No messages yet. Say hi!").foregroundStyle(JaceColor.muted).padding() }
                        let ms = messages ?? []
                        ForEach(Array(ms.enumerated()), id: \.element.id) { i, m in
                            let prev = i > 0 ? ms[i - 1] : nil
                            let grouped = prev?.uuid == m.uuid
                            HStack(alignment: .top, spacing: 10) {
                                if grouped { Color.clear.frame(width: 40, height: 1) } else { Avatar(person: face(m.uuid, m.name, m.avatar_url), size: 40) }
                                VStack(alignment: .leading, spacing: 2) {
                                    if !grouped {
                                        HStack(alignment: .firstTextBaseline) {
                                            Text(m.name).fontWeight(.semibold).foregroundStyle(m.uuid == mine ? JaceColor.green : JaceColor.text)
                                            Text(stamp(m.sent_at)).font(.caption2).foregroundStyle(JaceColor.muted)
                                        }
                                    }
                                    Text(m.content + (m.edited_at != nil ? " (edited)" : "")).textSelection(.enabled)
                                }
                                Spacer(minLength: 0)
                            }
                            .padding(.horizontal, 12).padding(.top, grouped ? 1 : 10)
                            .id(m.id)
                        }
                    }
                    .padding(.vertical, 8)
                }
                .onChange(of: messages?.last?.id) { id in if let id { withAnimation { proxy.scrollTo(id, anchor: .bottom) } } }
            }
            HStack(spacing: 8) {
                TextField("Message \(title) on Poly+", text: $text, axis: .vertical)
                    .lineLimit(1...5)
                    .padding(.horizontal, 14).padding(.vertical, 9)
                    .background(JaceColor.panel, in: RoundedRectangle(cornerRadius: 20))
                    .onChange(of: text) { t in if t.count > 512 { text = String(t.prefix(512)) } }
                Button { send() } label: { Image(systemName: "arrow.up.circle.fill").font(.title) }
                    .disabled(sending || text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .accessibilityLabel("Send")
            }
            .padding(.horizontal, 12).padding(.vertical, 8)
        }
        .background(JaceColor.bg)
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .task {
            while !Task.isCancelled {
                await load()
                try? await Task.sleep(nanoseconds: 6_000_000_000)
            }
        }
    }

    func stamp(_ iso: String) -> String {
        let f = ISO8601DateFormatter()
        f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        guard let d = f.date(from: iso) ?? ISO8601DateFormatter().date(from: iso) else { return "" }
        return d.formatted(date: Calendar.current.isDateInToday(d) ? .omitted : .abbreviated, time: .shortened)
    }

    func load() async {
        do {
            let r: PolyMessages = try await store.api.get("/polyplus/chats/\(id)/messages")
            mine = r.me
            var byId = Dictionary(uniqueKeysWithValues: (messages ?? []).map { ($0.id, $0) })
            for m in r.messages { byId[m.id] = m }
            messages = byId.values.sorted { $0.id < $1.id }
            error = nil
            if let last = r.messages.last, last.id > lastRead {
                lastRead = last.id
                _ = try? await store.api.call("POST", "/polyplus/chats/\(id)/read", body: ["message_id": last.id])
            }
        } catch { self.error = error.localizedDescription }
    }

    func send() {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, !sending else { return }
        sending = true
        Task {
            do {
                let m: PolyMessage = try await store.api.post("/polyplus/chats/\(id)/messages", ["content": t])
                text = ""
                messages = (messages ?? []).filter { $0.id != m.id } + [m]
            } catch { store.show(error.localizedDescription) }
            sending = false
        }
    }
}

/// Find people (like the website's): search by @handle, display name, Jace or Minecraft name.
struct FindPeopleView: View {
    @EnvironmentObject var store: Store
    @EnvironmentObject var router: Router
    @State private var q = ""
    @State private var results: [Found] = []
    struct Found: Identifiable { let p: Person; let friend: Bool; var id: String { p.uuid } }
    @State private var note: String?

    var body: some View {
        List {
            Section {
                TextField("@handle, name or Minecraft name", text: $q)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
            } footer: { Text("Only people who let anyone find them, your friends, and an exact @handle show up.") }
            .rowBg()
            if let n = note { Text(n).foregroundStyle(JaceColor.green).rowBg() }
            Section {
                if q.trimmingCharacters(in: .whitespaces).count >= 2 && results.isEmpty { Text("Nobody found yet.").foregroundStyle(JaceColor.muted) }
                ForEach(results) { r in
                    let p = r.p, friend = r.friend
                    HStack {
                        Button { router.go(.profile(p.uuid, nil)) } label: {
                            PersonRow(person: p, line: p.handle.map { "@\($0)" } ?? (friend ? "Your friend" : p.name))
                        }
                        .foregroundStyle(JaceColor.text)
                        if friend { Button("Message") { router.go(.chat(.direct(p.uuid), p.shownName)) } }
                        else { Button("Add") { add(p) } }
                    }
                    .buttonStyle(.borderless)
                    .rowBg()
                }
            }
        }
        .jaceList()
        .navigationTitle("Find people")
        .task(id: q) {
            let term = q.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "^[@#]", with: "", options: .regularExpression)
            guard term.count >= 2 else { results = []; return }
            try? await Task.sleep(nanoseconds: 300_000_000)
            if Task.isCancelled { return }
            do {
                let data = try await store.api.call("GET", "/users?q=\(term.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? term)")
                let raw = (store.api.json(data)["users"] as? [[String: Any]]) ?? []
                results = raw.compactMap { u -> Found? in
                    guard let d = try? JSONSerialization.data(withJSONObject: u), let p = try? JSONDecoder().decode(Person.self, from: d) else { return nil }
                    return Found(p: p, friend: u["is_friend"] as? Bool == true)
                }
            } catch { note = error.localizedDescription }
        }
    }

    func add(_ p: Person) {
        Task {
            if await store.act({ try await $0.addFriend(uuid: p.uuid) }) { note = "Friend request sent to \(p.shownName)"; await store.refreshFriends() }
        }
    }
}

/// Report a message or a person to Jace Social's staff (the website's Report). target: [scope, message_id] or [uuid].
struct ReportView: View {
    @EnvironmentObject var store: Store
    @Environment(\.dismiss) private var dismiss
    let what: String
    let target: [String: Any]
    @State private var reason = ""
    @State private var details = ""
    @State private var busy = false
    static let reasons = [("spam", "Spam"), ("harassment", "Bullying or harassment"), ("hate", "Hate"), ("sexual", "Sexual content"),
                          ("violence", "Violence or threats"), ("scam", "Scam or phishing"), ("other", "Something else")]

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    ForEach(Self.reasons, id: \.0) { r in
                        Button { reason = r.0 } label: {
                            HStack { Text(r.1).foregroundStyle(JaceColor.text); Spacer(); if reason == r.0 { Image(systemName: "checkmark").foregroundStyle(JaceColor.green) } }
                        }
                    }
                } header: { Text("What's wrong?") } footer: { Text("Jace Social's staff will look at it. They won't tell anyone it was you.") }
                Section("Anything else they should know (optional)") {
                    TextField("Details", text: $details, axis: .vertical).lineLimit(2...6)
                }
            }
            .navigationTitle("Report \(what)")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Report") {
                        busy = true
                        var body = target
                        body["reason"] = reason
                        let d = details.trimmingCharacters(in: .whitespacesAndNewlines)
                        if !d.isEmpty { body["details"] = String(d.prefix(1000)) }
                        Task {
                            if await store.act({ _ = try await $0.call("POST", "/reports", body: body) }) { store.show("Thanks - it's reported"); dismiss() }
                            busy = false
                        }
                    }
                    .disabled(reason.isEmpty || busy)
                }
            }
        }
    }
}
