import SwiftUI
import XCTest
@testable import JaceSocialKit

/// The parts of JaceSocialKit that don't need a server or a screen. Run on an iPhone simulator
/// (native.yml: `xcodebuild test -scheme JaceSocialKit`).
final class JaceSocialKitTests: XCTestCase {
    func testInviteCodeFromLinksAndCodes() {
        XCTAssertEqual(inviteCode("abc123"), "abc123")
        XCTAssertEqual(inviteCode("https://social.jace.company/invite/abc123"), "abc123")
        XCTAssertEqual(inviteCode("  https://social.jace.company/invite/abc123/?x=1#y \n"), "abc123")
        XCTAssertEqual(inviteCode("jacesocial://invite/Zz_9-"), "Zz_9-")
    }

    @MainActor
    func testVersionsCompare() {
        XCTAssertTrue(Store.newer("2.1.0", than: "2.0.9"))
        XCTAssertTrue(Store.newer("10.0.0", than: "9.9.9"))
        XCTAssertFalse(Store.newer("2.0.0", than: "2.0.0"))
        XCTAssertFalse(Store.newer("1.9", than: "2.0.0"))
        XCTAssertTrue(Store.newer("2.0.1", than: "2.0"))
    }

    func testChannelsGroupUnderTheirCategories() {
        let channels = [
            Channel(id: "cat2", name: "Voice", kind: "category", position: 5),
            Channel(id: "loose", name: "welcome", position: 0),
            Channel(id: "cat1", name: "Text", kind: "category", position: 1),
            Channel(id: "b", name: "chat", parent_id: "cat1", position: 3),
            Channel(id: "a", name: "rules", parent_id: "cat1", position: 2),
            Channel(id: "v", name: "Lounge", kind: "voice", parent_id: "cat2", position: 6),
            Channel(id: "orphan", name: "old", parent_id: "gone", position: 9),
        ]
        let groups = channelLayout(channels)
        XCTAssertEqual(groups.map(\.id), ["", "cat1", "cat2"])
        XCTAssertEqual(groups[0].channels.map(\.id), ["loose", "orphan"])
        XCTAssertEqual(groups[1].channels.map(\.id), ["a", "b"])
        XCTAssertEqual(groups[2].channels.map(\.id), ["v"])
        XCTAssertEqual(channelIcon("voice"), "speaker.wave.2.fill")
        XCTAssertEqual(channelIcon("text"), "number")
    }

    func testFormattingMarksAndLinks() {
        XCTAssertEqual(plain("**bold** and *it* `code` ~~gone~~"), "bold and it code gone")
        let out = rich("see https://social.jace.company now", who: { _ in nil })
        XCTAssertTrue(out.runs.contains { $0.link?.host == "social.jace.company" })
        let mention = rich("hi <@0123456789abcdef0123456789abcdef>", who: { _ in Person(uuid: "0123456789abcdef0123456789abcdef", name: "Steve") })
        XCTAssertEqual(String(mention.characters), "hi @Steve")
    }

    func testServerTimes() {
        XCTAssertNotNil(parseTime("2026-10-12T12:00:00.123+00:00"))
        XCTAssertNotNil(parseTime("2026-10-12T12:00:00Z"))
        XCTAssertNil(parseTime("yesterday"))
        XCTAssertEqual(timeOf("2026-10-12T12:34:00Z", nil).isEmpty, false)
    }

    func testAccentColours() {
        XCTAssertEqual(JaceColor.apply(nil, systemDark: true), "dark#3ddc841.0")
        // a bad colour falls back to the default accent
        var s = Settings()
        s.accent = "red"
        XCTAssertTrue(JaceColor.apply(s, systemDark: true).contains("#3ddc84"))
        s.accent = "#4f8fd6"
        s.theme = "system"
        XCTAssertTrue(JaceColor.apply(s, systemDark: false).hasPrefix("light#4f8fd6"))
        XCTAssertTrue(JaceColor.light)
        JaceColor.apply(nil, systemDark: true)
    }

    /// Jace Social's own app must keep reading the Keychain item it always used, or everyone who
    /// updates would be signed out.
    func testStandaloneHostKeepsTheSignIn() {
        let h = JaceSocialHost.standalone
        XCTAssertEqual(h.keychainService, "dev.jacedeb.jacesocial")
        XCTAssertEqual(h.tokenKey, "session")
        XCTAssertEqual(h.accountsKey, "accounts")
        XCTAssertEqual(h.callbackScheme, "jacesocial")
        XCTAssertTrue(h.showsAppUpdates)
        let e = JaceSocialHost.embedded(in: "Jace", keychainService: "company.jace.hub", tokenKey: "t", callbackScheme: "company.jace.hub", jaceAccountName: "jace")
        XCTAssertFalse(e.showsAppUpdates)
        XCTAssertFalse(e.allowsTestArguments)
        XCTAssertEqual(e.accountsKey, "t.accounts")
        XCTAssertEqual(e.jaceAccountName, "jace")
    }

    func testModelsDecode() throws {
        let json = Data(#"{"servers":[{"id":"s1","name":"Jace Craft","icon_url":null,"unread":3}]}"#.utf8)
        let d = try JSONDecoder().decode(ServersData.self, from: json)
        XCTAssertEqual(d.servers.first?.name, "Jace Craft")
        XCTAssertEqual(d.servers.first?.unread, 3)
    }
}
