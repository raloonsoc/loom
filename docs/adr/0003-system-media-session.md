# 0003. System media session

- Status: Accepted
- Date: 2026-12-06

## Context

Loom has to appear in each OS's media overlay and answer the media keys: System Media Transport Controls on Windows, `MPNowPlayingInfoCenter` and `MPRemoteCommandCenter` on macOS, and MPRIS on the D-Bus session bus on Linux. `loom-os` may only depend on `loom-domain`, OS callbacks arrive on foreign threads, and the UI thread must never block. ADR 0001 already lists `souvlaki` for this.

## Decision

- **Windows and macOS:** `souvlaki` `0.9` drives SMTC and `MPNowPlayingInfoCenter`/`MPRemoteCommandCenter`; Loom does not bind them directly. Both strip `file://` from the artwork URL and read the raw path.
- **Linux:** Loom serves MPRIS itself with `zbus` `5.19` (pure Rust, no `libdbus`). souvlaki's zbus backend never emits `Seeked` and reports `Position` as the last published value, so shells that poll `Position` show a frozen scrubber. Loom's `org.mpris.MediaPlayer2.Player` computes `Position` on read by extrapolating from the last published position while playing, emits `Seeked` when a published position departs from that extrapolation by more than `SEEK_TOLERANCE` within the same track, gives every track its own `mpris:trackid` so `SetPosition` for a stale track is ignored, and publishes artwork as a percent-encoded `file://` URI. A dedicated thread owns the blocking D-Bus connection and receives updates from the UI over a bounded channel, so the UI thread never blocks.
- **Interface:** `loom_os::MediaSession` is the only public type. It is created from the window's `RawWindowHandle` after the window exists, publishes `loom_domain::NowPlaying`, and is cleared when the queue ends. Each platform module (`windows.rs`, `macos.rs`, `linux.rs`, `unsupported.rs`) provides the same internal `Controls` type, so `MediaSession` holds no platform code.
- **Requests:** OS events are mapped to `loom_domain::MediaControlRequest` and handed to a `RequestSender` over a bounded channel (`REQUEST_CAPACITY`). The callback only calls `try_send`; a full queue drops the request with a `warn!`. `loom-ui` drains the channel on a timer and maps requests to `loom_audio::Command`, so the OS never talks to the engine.
- **Fallback:** if the session cannot be created (unexpected window handle, no D-Bus session bus, platform error, unsupported OS), `MediaSession::new` logs a `warn!` and returns a disabled session that ignores updates. Startup never fails because of media controls. The D-Bus session bus is probed before starting the MPRIS thread, and a connection failure inside that thread only logs a `warn!`.
- **Artwork:** only local files from `loom_cache::CoverArtStore` are published. The authenticated `getCoverArt` URL carries the username, salt, and token, and MPRIS exposes metadata to every process on the session bus, so it never leaves Loom.
- **Position:** the position is published on track changes, state changes, and seeks only. The OS extrapolates from the playback state, so `Progress` events are never forwarded.

### Rejected alternatives

- Binding `windows` (SMTC) and `objc2-media-player` directly: two integrations to maintain for the same surface souvlaki already exposes on those platforms.
- souvlaki for Linux too: it neither emits `Seeked` nor extrapolates `Position`, which leaves GNOME and KDE scrubbers frozen or drifting. Patching it would mean maintaining a fork of the crate.
- souvlaki's default `use_dbus` feature: links the C `libdbus`, which must be installed on every Linux machine.
- A global hotkey hook for media keys: registering with the OS media session already routes the media keys to Loom.

## Consequences

- Seeking without an amount (some MPRIS clients) moves by `SEEK_STEP`.
- An unbundled macOS binary may not show in Now Playing; packaging is decided when the macOS backend is verified.
