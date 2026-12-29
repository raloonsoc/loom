// swift-tools-version: 6.2
import PackageDescription

let package = Package(
  name: "LoomCore",
  platforms: [.iOS(.v26), .macOS(.v26)],
  products: [.library(name: "LoomCore", targets: ["LoomCore"])],
  targets: [
    .target(name: "LoomCore"),
    .testTarget(name: "LoomCoreTests", dependencies: ["LoomCore"]),
  ]
)
