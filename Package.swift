// swift-tools-version:6.0
import PackageDescription
import Foundation

// Sparkle comes from the remote package by default (CI, Xcode). For offline builds or the Command
// Line Tools alone, SwiftPM cannot fetch the binary artifact; set CEIBO_SPARKLE_XCFRAMEWORK to an
// extracted Sparkle.xcframework (from the Sparkle-for-Swift-Package-Manager.zip release asset) to use it instead.
// SwiftPM only accepts binary target paths relative to the package root, so an absolute path is rewritten.
let localSparkle: String? = {
    guard let raw = ProcessInfo.processInfo.environment["CEIBO_SPARKLE_XCFRAMEWORK"], !raw.isEmpty else { return nil }
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().standardizedFileURL.pathComponents
    let target = URL(fileURLWithPath: raw).standardizedFileURL.pathComponents
    var i = 0
    while i < root.count, i < target.count, root[i] == target[i] { i += 1 }
    let parts = Array(repeating: "..", count: root.count - i) + target[i...]
    return parts.joined(separator: "/")
}()

let package = Package(
    name: "ceibo",
    platforms: [.macOS(.v15)],
    dependencies: localSparkle == nil
        ? [.package(url: "https://github.com/sparkle-project/Sparkle", from: "2.10.1")]
        : [],
    targets: [
        .executableTarget(name: "ceibo",
                          dependencies: [localSparkle == nil
                                         ? .product(name: "Sparkle", package: "Sparkle")
                                         : .target(name: "Sparkle")],
                          path: "Sources/ceibo",
                          swiftSettings: [.swiftLanguageMode(.v5)],
                          linkerSettings: [.unsafeFlags(["-Xlinker", "-rpath", "-Xlinker", "@executable_path/../Frameworks"])]),
        // Runs where the full Xcode toolchain exists (CI); the Command Line Tools alone lack the
        // swift-testing macro plugin, so `swift build` never compiles this target.
        .testTarget(name: "ceiboTests", dependencies: ["ceibo"], path: "Tests/ceiboTests",
                    swiftSettings: [.swiftLanguageMode(.v5)])
    ] + (localSparkle.map { [Target.binaryTarget(name: "Sparkle", path: $0)] } ?? [])
)
