// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "rec",
    platforms: [.macOS(.v15)],
    targets: [
        .executableTarget(name: "rec", path: "Sources/rec",
                          swiftSettings: [.swiftLanguageMode(.v5)])
    ]
)
