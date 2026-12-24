import AuthenticationServices
import SafariServices
import SwiftUI

/// Sign in with Jace (Apple's sign-in sheet) or with Minecraft (a code at microsoft.com/link).
/// Inside an app that's signed in to Jace (Jace for iPhone) it offers "Continue as @name": the sheet
/// already knows the Jace account, so it's one tap.
struct SignInView: View {
    @EnvironmentObject var session: Session
    @State private var busy: String?
    @State private var error: String?
    @State private var code: DeviceCode?
    @State private var browser: SheetPage?
    @State private var shown = false
    @State private var work: Task<Void, Never>?
    @State private var sheet = WebSignIn()

    var body: some View {
        ZStack {
            JaceBackdrop()
            ScrollView {
                VStack(spacing: 22) {
                    Spacer(minLength: 40)
                    JaceLogo(size: 92)
                        .scaleEffect(shown ? 1 : 0.6)
                        .opacity(shown ? 1 : 0)
                    VStack(spacing: 8) {
                        Text("Jace Social").font(.largeTitle.weight(.heavy))
                        Text("Friends, chat and servers - with Minecraft built in.")
                            .font(.body).foregroundStyle(JaceColor.muted).multilineTextAlignment(.center)
                    }
                    card
                    // (the links open the Terms and privacy page in the browser)
                    Text("By making an account, you agree to the [Terms of Service](https://social.jace.company/legal#terms) and [Privacy Policy](https://social.jace.company/legal#privacy).")
                        .font(.footnote).foregroundStyle(JaceColor.muted).tint(JaceColor.green).multilineTextAlignment(.center)
                        .padding(.horizontal, 8)
                    Spacer(minLength: 20)
                }
                .padding(24)
                .frame(maxWidth: 460)
                .frame(maxWidth: .infinity)
            }
        }
        .sheet(item: $browser) { page in SafariView(url: page.url) }
        .onAppear { withAnimation(.spring(response: 0.6, dampingFraction: 0.7)) { shown = true } }
        .onDisappear { work?.cancel(); sheet.close() }
    }

    private var card: some View {
        VStack(spacing: 14) {
            if let dc = code {
                VStack(spacing: 10) {
                    Text("Go to \(dc.verification_uri) and enter this code:").multilineTextAlignment(.center)
                    Text(dc.user_code).font(.system(.largeTitle, design: .monospaced).weight(.bold)).textSelection(.enabled)
                        .padding(.horizontal, 18).padding(.vertical, 8).jaceGlassCapsule()
                    Button("Open microsoft.com/link") { browser = URL(string: dc.verification_uri).map(SheetPage.init) }
                        .jaceProminentButton()
                }
                .transition(.scale.combined(with: .opacity))
            }
            if let b = busy {
                VStack(spacing: 10) {
                    ProgressView()
                    Text(b).foregroundStyle(JaceColor.muted).multilineTextAlignment(.center)
                    Button("Cancel") { cancel() }.jaceGlassButton()
                }
                .transition(.opacity)
            } else {
                GlassGroup(spacing: 14) {
                    VStack(spacing: 12) {
                        Button { start { await signInWithJace() } } label: {
                            VStack(spacing: 2) {
                                if let name = session.host.jaceAccountName {
                                    Text("Continue as @\(name)").font(.headline)
                                    Text("with your Jace account").font(.caption).opacity(0.8)
                                } else {
                                    Text("Sign in with Jace").font(.headline)
                                }
                            }
                            .frame(maxWidth: .infinity).padding(.vertical, 6)
                        }
                        .jaceProminentButton()
                        .controlSize(.large)
                        Button { start { await signInWithMinecraft() } } label: {
                            Label("Sign in with Minecraft", systemImage: "cube.fill").font(.headline)
                                .frame(maxWidth: .infinity).padding(.vertical, 6)
                        }
                        .jaceGlassButton()
                        .controlSize(.large)
                    }
                }
            }
            if let e = error {
                Label(e, systemImage: "exclamationmark.triangle.fill").font(.footnote)
                    .foregroundStyle(JaceColor.red).multilineTextAlignment(.center)
            }
        }
        .padding(22)
        .jaceGlassCard(28)
        .animation(.jaceSmooth, value: busy)
        .animation(.jaceSmooth, value: code)
    }

    private func start(_ job: @escaping () async -> Void) {
        work?.cancel()
        work = Task { await job() }
    }

    private func cancel() {
        work?.cancel()
        sheet.close()
        busy = nil
        code = nil
    }

    func signInWithJace() async {
        error = nil
        busy = "Finish signing in with Jace…"
        defer { busy = nil }
        do {
            let start = try await session.api.startJace()
            guard let url = URL(string: start.url) else { throw ApiError(status: 0, message: "Jace Social sent a bad sign-in link") }
            sheet.open(url, scheme: session.host.callbackScheme)
            defer { sheet.close() }
            for _ in 0..<200 {                          // up to ~5 minutes
                try await Task.sleep(nanoseconds: 1_500_000_000)
                if let s = try await session.api.pollJace(start) {
                    session.signedIn(s)
                    return
                }
                if sheet.cancelled { return }
            }
            error = "Sign-in took too long - try again"
        } catch is CancellationError {
        } catch {
            self.error = error.localizedDescription
        }
    }

    func signInWithMinecraft() async {
        error = nil
        defer { busy = nil; code = nil }
        do {
            let dc = try await session.api.startMinecraft()
            code = dc
            busy = "Waiting for you to enter the code…"
            while !Task.isCancelled {
                try await Task.sleep(nanoseconds: UInt64(dc.interval ?? 5) * 1_000_000_000)
                if let s = try await session.api.pollMinecraft(dc.ticket) {
                    browser = nil
                    session.signedIn(s)
                    return
                }
            }
        } catch is CancellationError {
        } catch {
            self.error = error.localizedDescription
        }
    }
}

/// A web page to show in a sheet.
struct SheetPage: Identifiable {
    let url: URL
    var id: String { url.absoluteString }
}

struct SafariView: UIViewControllerRepresentable {
    let url: URL
    func makeUIViewController(context: Context) -> SFSafariViewController { SFSafariViewController(url: url) }
    func updateUIViewController(_ vc: SFSafariViewController, context: Context) {}
}

/// Apple's sign-in sheet (ASWebAuthenticationSession) for Jace's sign-in page. It shares Safari's
/// cookies, so someone already signed in to Jace only has to say yes. Jace Social finishes the
/// sign-in on its side and the app picks it up by polling, then closes the sheet.
final class WebSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    private var session: ASWebAuthenticationSession?
    /// The person closed the sheet.
    private(set) var cancelled = false

    func open(_ url: URL, scheme: String) {
        close()
        cancelled = false
        let s = ASWebAuthenticationSession(url: url, callbackURLScheme: scheme) { [weak self] _, error in
            if let e = error as? ASWebAuthenticationSessionError, e.code == .canceledLogin {
                DispatchQueue.main.async { self?.cancelled = true }
            }
        }
        s.presentationContextProvider = self
        s.prefersEphemeralWebBrowserSession = false
        session = s
        s.start()
    }

    func close() {
        session?.cancel()
        session = nil
    }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        return scenes.flatMap(\.windows).first(where: \.isKeyWindow) ?? scenes.first?.windows.first ?? ASPresentationAnchor()
    }
}
