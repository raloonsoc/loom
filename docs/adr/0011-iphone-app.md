# 0011. iPhone app

- Status: Accepted
- Date: 2026-12-29

## Context

Loom runs on desktops and is being prepared for Android. People with an iPhone cannot use it, and the Android app has already settled how Loom behaves on a phone.

## Decision

- The iPhone app lives in `ios/` as an independent Xcode project. The Cargo workspace and the Gradle project do not know about it.
- It is native Swift with SwiftUI and shares no code with the other apps. It takes its behavior and its tests from the Android app.
- `LoomCore` is a Swift package with the logic and no UIKit, SwiftUI or AVFoundation. Its tests run on a Mac without a simulator.
- It is only for iPhone, with iOS 26 or later. iPad, CarPlay and Apple Watch are out of scope.
- It uses Apple's frameworks and no external libraries.
- It plays through AVFoundation, once a test on a real iPhone shows that consecutive songs play without a gap.
- It follows the same rules as the Android app: only what the server has in its library is shown and played, and Swift code may carry short comments that say why something is done.
- It may connect to servers over plain HTTP, because many people run theirs at home without a certificate. The sign-in screen says when a connection is not encrypted.
- Accounts are kept only in the Keychain of that iPhone.
- It is released separately from the other apps.

### Rejected alternatives

- Building the Android app for iOS with Kotlin Multiplatform: only its core has no Android dependency, and the player and the screens would still be written again.
- Reusing the Rust crates through UniFFI: background playback, the lock screen and downloads depend on Apple's own frameworks.
- Supporting older versions of iOS: it would mean designing for two generations of the system's look.

## Consequences

- Logic such as the queue, shuffle and lyrics exists three times, so a change in behavior may need every version.
- Contributors to the iPhone app need a Mac with Xcode 27.
- If AVFoundation leaves gaps between songs, the app needs its own audio engine and this decision has to be reviewed.
