import Foundation
import Security

/// The signed-in account: its token (in the Keychain) and the API that uses it. Also the account
/// switcher: the other accounts signed in on this phone (and bots you switched to).
final class Session: ObservableObject {
    @Published private(set) var token: String?
    @Published private(set) var accounts: [SavedAccount] = []
    private(set) lazy var api = Api { [weak self] in self?.token }

    let host: JaceSocialHost

    init(host: JaceSocialHost = .current) {
        self.host = host
        Keychain.service = host.keychainService
        Keychain.tokenKey = host.tokenKey
        token = Keychain.read()
        accounts = Keychain.read(account: host.accountsKey).flatMap { try? JSONDecoder().decode([SavedAccount].self, from: Data($0.utf8)) } ?? []
        // test builds: -jaceToken <t> signs in with that token (CI screenshots with native-test/mock_api.py).
        // Not through the Keychain: CI's unsigned simulator builds can't use it.
        #if DEBUG
        if host.allowsTestArguments, let t = UserDefaults.standard.string(forKey: "jaceToken") { token = t }
        #endif
    }

    /// Read the token again (the host app shares the Keychain item and may have signed in or out).
    func reload() {
        #if DEBUG
        if host.allowsTestArguments, UserDefaults.standard.string(forKey: "jaceToken") != nil { return }
        #endif
        let t = Keychain.read()
        if t != token { token = t }
    }

    func signedIn(_ s: SignedIn) { use(s.token) }

    private func use(_ t: String?) {
        Keychain.write(t)
        token = t
    }

    func signOut() async {
        let t = token
        await api.signOut()
        save(accounts.filter { $0.token != t })
        use(nil)
    }

    /// The server said the token is no good any more (401).
    func expired() {
        let t = token
        save(accounts.filter { $0.token != t })
        use(nil)
    }

    // --- account switcher
    /// Remember the account that's signed in now (after loading /me).
    func remember(_ me: Me) {
        guard let t = token else { return }
        remember(SavedAccount(uuid: me.uuid, name: me.shownName, avatar_url: me.avatar_url, token: t, is_bot: me.is_bot))
    }
    func remember(_ a: SavedAccount) { save(Array(([a] + accounts.filter { $0.uuid != a.uuid }).prefix(10))) }
    func switchTo(_ uuid: String) { if let a = accounts.first(where: { $0.uuid == uuid }) { use(a.token) } }
    func forget(_ uuid: String) { save(accounts.filter { $0.uuid != uuid }) }
    /// Sign in to another account: this one stays in the list.
    func addAnother() { use(nil) }

    private func save(_ list: [SavedAccount]) {
        accounts = list
        Keychain.write((try? JSONEncoder().encode(list)).flatMap { String(data: $0, encoding: .utf8) }, account: host.accountsKey)
    }
}

/// The Keychain item(s) of the host app (JaceSocialHost: service, token key).
enum Keychain {
    static var service = "dev.jacedeb.jacesocial"
    static var tokenKey = "session"

    private static func query(_ account: String) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service, kSecAttrAccount as String: account]
    }

    static func read(account: String? = nil) -> String? {
        let account = account ?? tokenKey
        var q = query(account)
        q[kSecReturnData as String] = true
        var out: AnyObject?
        guard SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let d = out as? Data else { return nil }
        return String(data: d, encoding: .utf8)
    }

    static func write(_ value: String?, account: String? = nil) {
        let account = account ?? tokenKey
        SecItemDelete(query(account) as CFDictionary)
        guard let v = value else { return }
        var q = query(account)
        q[kSecValueData as String] = Data(v.utf8)
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlock
        SecItemAdd(q as CFDictionary, nil)
    }
}
