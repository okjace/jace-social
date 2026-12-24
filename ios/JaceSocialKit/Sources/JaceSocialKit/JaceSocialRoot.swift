import SwiftUI

/// How an app hosts Jace Social: where its sign-in is kept, its URL scheme, its colours and what it
/// shows. Jace Social for iPhone uses `.standalone`; Jace for iPhone makes its own with `.embedded(...)`.
public struct JaceSocialHost {
    /// The app's name where Jace Social talks about "this app".
    public var appName: String
    /// The Keychain item the Jace Social token is kept in (service + account), and the one with the
    /// list of accounts signed in on this phone (the account switcher).
    public var keychainService: String
    public var tokenKey: String
    public var accountsKey: String
    /// The app's own URL scheme: the sign-in sheet (ASWebAuthenticationSession) needs one.
    public var callbackScheme: String
    /// The accent colour ("#rrggbb") until someone picks their own in Settings -> Appearance.
    public var accentHex: String
    /// Offer Jace Social's own updates (its AltStore / SideStore source). Only for Jace Social's app:
    /// a host app updates itself.
    public var showsAppUpdates: Bool
    /// The Jace account the host app is signed in with (its username), if it has one: the sign-in
    /// screen then offers "Continue as @name".
    public var jaceAccountName: String?
    /// Test builds (DEBUG) read -jaceToken / -jaceOpen from the launch arguments (CI screenshots).
    public var allowsTestArguments: Bool
    /// Sent to the API as the User-Agent's first part ("JaceSocialiOS/2.1.0").
    public var userAgent: String
    /// What presence says you're using (the website shows it under your name).
    public var presenceApp: String

    public init(appName: String, keychainService: String, tokenKey: String, accountsKey: String, callbackScheme: String,
                accentHex: String = "#3ddc84", showsAppUpdates: Bool = false, jaceAccountName: String? = nil,
                allowsTestArguments: Bool = false, userAgent: String? = nil, presenceApp: String = "jace-social-mobile") {
        self.appName = appName
        self.keychainService = keychainService
        self.tokenKey = tokenKey
        self.accountsKey = accountsKey
        self.callbackScheme = callbackScheme
        self.accentHex = accentHex
        self.showsAppUpdates = showsAppUpdates
        self.jaceAccountName = jaceAccountName
        self.allowsTestArguments = allowsTestArguments
        let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "?"
        self.userAgent = userAgent ?? "JaceSocialiOS/\(version)"
        self.presenceApp = presenceApp
    }

    /// Jace Social for iPhone itself (ios/ in the jace-social repository).
    public static let standalone = JaceSocialHost(
        appName: "Jace Social", keychainService: "dev.jacedeb.jacesocial", tokenKey: "session", accountsKey: "accounts",
        callbackScheme: "jacesocial", showsAppUpdates: true, allowsTestArguments: true)

    /// Jace Social inside another app (like Jace for iPhone), kept in that app's Keychain.
    public static func embedded(in appName: String, keychainService: String, tokenKey: String, callbackScheme: String,
                                jaceAccountName: String? = nil) -> JaceSocialHost {
        JaceSocialHost(appName: appName, keychainService: keychainService, tokenKey: tokenKey,
                       accountsKey: tokenKey + ".accounts", callbackScheme: callbackScheme, jaceAccountName: jaceAccountName,
                       userAgent: "JaceSocialKit (\(appName))/\(Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "?")",
                       presenceApp: "jace-social-mobile")
    }

    /// The host in use (set by JaceSocialRootView).
    static var current = JaceSocialHost.standalone

    /// The app's version (shown in You).
    static var appVersion: String { Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "" }
}

/// All of Jace Social: sign-in, then chats, servers and you. Give it the whole screen.
///
///     JaceSocialRootView()                                       // Jace Social's own app
///     JaceSocialRootView(host: .embedded(in: "Jace", ...))       // inside another app
public struct JaceSocialRootView: View {
    @StateObject private var session: Session
    @Environment(\.scenePhase) private var phase

    public init(host: JaceSocialHost = .standalone) {
        JaceSocialHost.current = host
        JaceColor.defaultAccent = host.accentHex
        _session = StateObject(wrappedValue: Session(host: host))
    }

    public var body: some View {
        SwiftUI.Group {
            if session.token == nil {
                SignInView().tint(JaceColor.green)
            } else {
                MainView(session: session).id(session.token)
            }
        }
        .environmentObject(session)
        .animation(.jaceSmooth, value: session.token == nil)
        // the host app may have signed in or out meanwhile (it shares the Keychain item)
        .onChange(of: phase) { p in if p == .active { session.reload() } }
    }
}

extension Animation {
    /// iOS 17's .smooth, and an ease before it.
    static var jaceSmooth: Animation {
        if #available(iOS 17.0, *) { return .smooth(duration: 0.35) }
        return .easeInOut(duration: 0.3)
    }
}
