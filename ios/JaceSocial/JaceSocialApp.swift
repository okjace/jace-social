import JaceSocialKit
import SwiftUI

/// Jace Social for iPhone: all of it is in the JaceSocialKit package (ios/JaceSocialKit, shared with
/// Jace for iPhone); this app only starts it.
@main
struct JaceSocialApp: App {
    var body: some Scene {
        WindowGroup {
            JaceSocialRootView(host: .standalone)
        }
    }
}
