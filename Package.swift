// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "ceibo",
    platforms: [.macOS(.v15)],
    targets: [
        .executableTarget(name: "ceibo", path: "Sources/ceibo",
                          swiftSettings: [.swiftLanguageMode(.v5)])
    ]
)
