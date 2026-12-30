// swift-tools-version: 6.0
// The sources and the XCFramework are built by scripts/build-ios-core.sh.
import PackageDescription

let package = Package(
    name: "GameCore",
    platforms: [.iOS(.v17)],
    products: [.library(name: "GameCore", targets: ["GameCore"])],
    targets: [
        .target(name: "GameCore", dependencies: ["GameCoreFFI"]),
        .binaryTarget(name: "GameCoreFFI", path: "GameCoreFFI.xcframework"),
    ]
)
