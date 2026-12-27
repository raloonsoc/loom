# 0001. Library stack

- Status: Accepted, `gpui-kit` superseded by [ADR 0007](0007-rune-ui-toolkit.md)
- Date: 2026-12-04

## Context

Loom is a GPUI desktop client. GPUI ships its own async executor, so any dependency that requires a `tokio` runtime forces a second runtime into the process. The stack follows `joordih/krad-ade`, which ships GPUI with the same constraints.

## Decision

Each crate adds a library from this catalog to `[workspace.dependencies]` and to its own manifest in the change that first uses it. Unused entries are not declared ahead of time, because Cargo reports them as unused dependencies.

| Library | Version | Crate | Purpose |
|---|---|---|---|
| `gpui-kit` | `=0.11.0` | `loom-ui`, `loom-app` | GPUI, components, and default assets |
| `ureq` | `3.5`, features `json`, `rustls`, no defaults | `loom-subsonic`, `loom-update` | Blocking HTTP on background threads |
| `md-5` | `0.11` | `loom-subsonic` | Subsonic salt + token authentication |
| `getrandom` | `0.4` | `loom-subsonic` | Fresh random salt per request from the OS source, without the full `rand` stack |
| `mockito` | `1.7` (dev) | `loom-subsonic`, `loom-update` | HTTP mocks without an async test runtime |
| `symphonia` | `0.6`, feature `all` | `loom-audio` | Pure Rust demuxing and decoding |
| `symphonia-adapter-libopus` | `0.3`, feature `bundled` | `loom-audio` | Opus decoding through libopus, compiled from source and linked statically |
| `cpal` | `0.18` | `loom-audio` | Audio output |
| `objc2-av-foundation`, `objc2-core-media` | `0.3`, minimal features | `loom-audio` (macOS) | Apple's player for Dolby and surround ([0009](0009-macos-spatial-audio.md)) |
| `objc2`, `objc2-foundation`, `block2`, `dispatch2` | `0.6`, `0.3`, `0.6`, `0.3` | `loom-audio` (macOS) | Objective-C calls and the main queue for that player |
| `objc2-core-audio` | `0.3` | `loom-audio` (macOS) | Transport type of the output device |
| `ringbuf` | `0.6` | `loom-audio` | Lock-free SPSC buffer between stream and output |
| `rubato` | `5.1` | `loom-audio` | Resampling when the track and device rates differ |
| `rusqlite` | `0.43`, feature `bundled` | `loom-cache` | Metadata, queue, and history persistence |
| `blake3` | `1.8` | `loom-cache` | Cover art cache keys |
| `keyring` | `4.2` | `loom-cache` | Credential storage |
| `sha2` | `0.11` | `loom-update` | Verifying the SHA-256 digest GitHub publishes for each release asset |
| `flate2`, `tar` | `1.1`, `0.4` | `loom-update` (macOS, Linux) | Unpacking the `.tar.gz` release archives |
| `souvlaki` | `0.9`, feature `use_zbus`, no defaults | `loom-os` (Windows, macOS) | SMTC and NowPlaying |
| `zbus` | `5.19` | `loom-os` (Linux) | MPRIS on the D-Bus session bus without linking `libdbus` |
| `serde`, `serde_json` | `1` | domain and adapters | Serialization at the boundaries |
| `thiserror` | `2` | library crates | Error enums |
| `anyhow` | `1` | `loom-app` | Top-level error handling |
| `dirs` | `7.0` | `loom-app` | Platform config and cache folders, injected into the crates that need them |
| `tracing`, `tracing-subscriber`, `tracing-appender` | `0.1`, `0.3`, `0.2` | all, `loom-app` | Logging and daily-rotated log files |
| `futures` | `0.3` | `loom-ui` | Combinators over GPUI tasks |
| `image` | `0.25`, features `jpeg`, `png`, `webp`, no defaults | `loom-ui` | Cover art decoding |

When `gpui-kit` is added, `[profile.dev.package]` sets `opt-level = 3` for `gpui-pre`, `gpui-component`, `gpui-kit`, `gpui-kit-assets`, `gpui-pre-macros`, `gpui-pre-platform`, `taffy`, `rustybuzz`, and later `symphonia`, so debug builds stay responsive.

### Rejected alternatives

- `reqwest` and `sqlx` require a `tokio` runtime alongside the GPUI executor. Blocking `ureq` and `rusqlite` calls on background threads fit GPUI's model, and a blocking stream read on a dedicated thread feeds the audio ring buffer directly.
- `libmpv` is a C system dependency that must be packaged per platform. `symphonia` + `cpal` is pure Rust, at the cost of implementing gapless playback and crossfade in `loom-audio`.
- `wiremock` requires `tokio` in tests.
- Pure Rust Opus decoders (`symphonia-opus`, `symphonia-adapter-oporus`, `symphonia-adapter-opus-rs`) are recent and lightly used; a decoder fault is audible. `libopus` is the reference decoder, and the bundled build links it statically, so unlike `libmpv` nothing is packaged per platform. Server-side transcoding remains the fallback for a stream that fails to decode.
- `gpui-kit` `0.12.0` fails to build: `gpui-pre-macros` `0.3.15` calls the unstable `str::trim_prefix` (`trim_prefix_suffix`), which is not stable on `nightly-2026-10-20` or `nightly-2026-12-01`. It is pinned with `=` because `gpui-kit` ships breaking minor releases weekly.

## Consequences

- Building `loom-audio` requires `cmake` on developer machines and CI, because `libopus` is compiled from source.
- Upgrading `gpui-kit` is a deliberate change that must build with the pinned toolchain.
- Edition 2024 and `resolver = "3"` are used; the toolchain stays at `nightly-2026-10-20`, matching krad-ade.
