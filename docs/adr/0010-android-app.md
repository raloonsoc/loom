# 0010. Android app

- Status: Accepted
- Date: 2026-12-29

## Context

Loom only runs on desktops. Alejandro12120 wrote Bloom, a Subsonic and OpenSubsonic player for Android with Loom's look, and agreed to bring it here under Loom's licenses. It is Kotlin with Compose and Media3, and covers phones, Android Auto and Wear OS.

## Decision

- The Android app lives in `android/` as an independent Gradle project. The Cargo workspace does not know about it, and neither build calls the other.
- It stays native Kotlin and shares no Rust crate with the desktop app. What both share is the name, the look and the server protocol.
- It only shows and plays what the server has in its library. Songs a server offers from elsewhere are left out when its answers are read.
- It enters the repository as a single commit credited to its developers, without its previous history.
- Kotlin code may carry short comments that say why something is done. The rule against comments still covers Rust, TOML and the `justfile`.
- Desktop and Android are released separately.

### Rejected alternatives

- Reusing the Rust crates through UniFFI: the queue, client and audio engine already exist in Kotlin, and background playback, the car and the watch depend on Android's own media stack.
- Porting the Rune interface to Android: it would lose the system's media, widget and watch surfaces.
- A separate repository: the brand and the behavior against servers would drift apart, with issues split in two places.

## Consequences

- Logic such as the queue, shuffle and lyrics exists twice, so a change in behavior may need both versions.
- Contributors to the Android app need a JDK and the Android SDK; contributors to the desktop app need neither.
- The existing checks do not build the Android app until it has its own.
