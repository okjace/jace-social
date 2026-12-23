// swift-tools-version:5.9
// JaceSocialKit: Jace Social for iPhone as a Swift package (ios/JaceSocialKit/). It's at the root of
// the repository so other apps can add it straight from GitHub (SwiftPM only looks here):
//   .package(url: "https://github.com/okjace/jace-social", branch: "main")  ->  product "JaceSocialKit"
// Used by Jace Social for iPhone (ios/) and Jace for iPhone (github.com/okjace/jace-ios).
import PackageDescription

let package = Package(
    name: "JaceSocialKit",
    platforms: [.iOS(.v16)],
    products: [
        .library(name: "JaceSocialKit", targets: ["JaceSocialKit"]),
    ],
    dependencies: [
        // calls and voice rooms (Google's WebRTC, built as a Swift package)
        .package(url: "https://github.com/stasel/WebRTC", exact: "153.0.0"),
    ],
    targets: [
        .target(
            name: "JaceSocialKit",
            dependencies: [.product(name: "WebRTC", package: "WebRTC")],
            path: "ios/JaceSocialKit/Sources/JaceSocialKit",
            resources: [.process("Resources")]
        ),
        .testTarget(
            name: "JaceSocialKitTests",
            dependencies: ["JaceSocialKit"],
            path: "ios/JaceSocialKit/Tests/JaceSocialKitTests"
        ),
    ]
)
