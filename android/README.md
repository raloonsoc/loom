# Loom for Android

A light, native Android music player for Subsonic and OpenSubsonic servers, with Android Auto and a Wear OS app. It is not published yet.

## Build

Needs JDK 17 or newer and the Android SDK with platform 37.2. Set `ANDROID_HOME`, or put the path in `local.properties` as `sdk.dir=/path/to/sdk`. Run everything from this folder.

```bash
./gradlew :core:test :player:testDebugUnitTest  # unit tests
./gradlew :app:lintDebug :wear:lintDebug          # lint, which has to pass too
./gradlew :app:installDebug                     # installs next to the release app, as a separate app
./gradlew :app:assembleRelease                  # app/build/outputs/apk/release/app-release.apk
./gradlew :wear:assembleRelease                 # wear/build/outputs/apk/release/wear-release.apk, for a Wear OS watch
```

The release build is signed with the local debug key for now. Android only updates an app signed with the same key, so it needs a permanent one before anyone else installs it.

## Layout

- `core`: plain Kotlin, no Android. The queue, both shuffles, lyrics and the Subsonic client.
- `player`: accounts, library, listening history, settings and `Playback`, which decides what sounds. Shared by the phone and the watch; `Wire` is what they say to each other. It has no screens.
- `app/data`, `app/playback`: downloads, covers, the lock screen and the car.
- `app/watch`: answers the watch.
- `app/ui`: Compose screens.
- `wear`: the watch app. It controls the phone or plays by itself. It must have the same application id and signature as the phone's app: that is what lets them talk, and what makes the media icon on the watch face open it.

## Developers

- [Alejandro12120](https://github.com/Alejandro12120)
- [Raúl Alonso](https://github.com/raloonsoc)

## License

Dual-licensed under [MIT](../LICENSE-MIT) or [Apache-2.0](../LICENSE-APACHE), like the rest of Loom. Icons by [Hugeicons](licenses/Hugeicons-MIT.md), font [Inter](licenses/Inter-OFL.txt).
