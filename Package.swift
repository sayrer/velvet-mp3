// swift-tools-version:5.9
import PackageDescription

// The encoder comes as a compiled framework from the release, so nobody needs Rust to use this package.
// To work on the encoder itself, run swift/build.sh and set VELVET_LOCAL=1.
// The release workflow writes the address and the checksum (tools/stamp.sh).
let encoder: Target = Context.environment["VELVET_LOCAL"] != nil
    ? .binaryTarget(name: "CVelvetMP3", path: "swift/CVelvetMP3.xcframework")
    : .binaryTarget(
        name: "CVelvetMP3",
        url: "https://github.com/marcoarment/velvet-mp3/releases/download/v0.1.2/CVelvetMP3.xcframework.zip",
        checksum: "00644d1cdf3d1a69ac46ba2dab3af111a2c3f0175f3adf2c454db1b688b69d6b"
    )

let package = Package(
    name: "VelvetMP3",
    platforms: [.iOS(.v15), .macOS(.v12)],
    products: [.library(name: "VelvetMP3", targets: ["VelvetMP3"])],
    targets: [
        encoder,
        .target(
            name: "VelvetMP3",
            dependencies: ["CVelvetMP3"],
            path: "swift/Sources/VelvetMP3",
            linkerSettings: [
                .linkedFramework("Foundation"),
            ]
        ),
        .testTarget(name: "VelvetMP3Tests", dependencies: ["VelvetMP3"], path: "swift/Tests/VelvetMP3Tests"),
    ]
)
