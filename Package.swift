// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "ceibo",
    platforms: [.macOS(.v15)],
    targets: [
        .executableTarget(name: "ceibo", path: "Sources/ceibo",
                          swiftSettings: [.swiftLanguageMode(.v5)]),
        // Runs where the full Xcode toolchain exists (CI); the Command Line Tools alone lack the
        // swift-testing macro plugin, so `swift build` never compiles this target.
        .testTarget(name: "ceiboTests", dependencies: ["ceibo"], path: "Tests/ceiboTests",
                    swiftSettings: [.swiftLanguageMode(.v5)])
    ]
)
