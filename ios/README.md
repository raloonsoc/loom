# Loom for iPhone

A native iPhone music player for Subsonic and OpenSubsonic servers. It is at an early stage and is not published yet.

## Build

Needs a Mac with Xcode 27 and its iOS platform, which `xcodebuild -downloadPlatform iOS` installs. Open `Loom.xcodeproj`, or run from this folder:

```bash
swift test --package-path LoomCore  # unit tests, without a simulator
xcrun swift-format format --in-place --recursive Loom LoomTests LoomCore/Package.swift LoomCore/Sources LoomCore/Tests
xcodebuild -project Loom.xcodeproj -scheme Loom -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath build.noindex test  # tests of the app
```

To install it on an iPhone, add your Apple account in Xcode's settings and create `Config/Signing.local.xcconfig`, which Git ignores:

```
DEVELOPMENT_TEAM = YOUR_TEAM_ID
```

Debug builds are a separate app, called Loom Debug.

## Layout

- `LoomCore`: a Swift package with the logic and no screens or audio.
- `Loom/Playback`: `Player`, which decides how each song follows the previous one.
- `Loom`: the app, in SwiftUI.
- `LoomTests`: tests that need the system's player. They stream the songs in `Samples`, one tone cut in two, so any silence shows up.
