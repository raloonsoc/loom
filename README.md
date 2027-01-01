<p align="center">
  <img src="docs/screenshots/banner.png" width="100%" alt="Loom: a native desktop music player for Subsonic and OpenSubsonic servers">
</p>

<p align="center">
  <strong>A native desktop music player for your Subsonic and OpenSubsonic library.</strong>
</p>

<p align="center">
  <em>Early development: browse your albums, stream them through a native audio engine, follow synced lyrics and control playback from your OS media keys.</em>
</p>

<p align="center">
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-18181b?style=flat-square">
  <img alt="Rust nightly" src="https://img.shields.io/badge/rust-nightly-18181b?style=flat-square&logo=rust">
  <img alt="Built with Rune" src="https://img.shields.io/badge/built%20with-Rune-18181b?style=flat-square">
  <img alt="OpenSubsonic" src="https://img.shields.io/badge/API-Subsonic%20%7C%20OpenSubsonic-a3e635?style=flat-square">
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#contributing">Contributing</a>
</p>

---

Loom is a desktop client for self-hosted music servers that speak the **Subsonic** or **OpenSubsonic** API, such as [Navidrome](https://www.navidrome.org/), [Gonic](https://github.com/sentriz/gonic) and [Airsonic](https://airsonic.github.io/). It puts your albums, artwork and lyrics first, and stays out of the way while the music plays.

It is written in Rust and drawn with [Rune](https://github.com/anomalyco/rune), a GPU-accelerated UI toolkit. Audio is decoded natively with [Symphonia](https://github.com/pdeljanov/Symphonia) and `libopus`, played through `cpal`, and wired into the media controls of macOS, Windows and Linux. No Electron, no web view.

<p align="center">
  <img src="docs/screenshots/nowplaying.png" width="100%" alt="Loom's Now playing sheet with album artwork, transport controls and the Up next queue">
</p>

## Features

### Your library, artwork first

- **Album grid** that stays smooth on large libraries, with **Play** over any cover.
- **Album and artist pages** that fill the window with their artwork and take its colors, with **Play**, **Shuffle** and a **favorite** toggle.
- **Opens at once**: your library and its covers are kept on your computer, and Loom asks your server for changes behind them.
- **Track list** with featured artists, per-track favorites, a live playing indicator and a **Filter songs** field.

<p align="center">
  <img src="docs/screenshots/grid.png" width="100%" alt="Album grid with cover art and the persistent player bar">
</p>

<p align="center">
  <img src="docs/screenshots/album.png" width="100%" alt="Album page with its artwork across the window, the track list and the playing track highlighted">
</p>

### Playback that feels native

- **Persistent player bar** with artwork, shuffle, previous, play/pause, next, repeat, seek and volume.
- **Now playing sheet** that slides up over the library, with large artwork, a heart for the song that plays, and **Lyrics** and **Up next** beside it.
- **Native audio engine**: HTTP streams read into a bounded buffer, decoded with Symphonia (and `libopus` for Opus), resampled and played through `cpal`, driven by a playback state machine.
- **Songs without a silence between them**, and an optional **crossfade** of up to 12 seconds.
- **Dolby Atmos and surround on macOS**: Atmos, Dolby Digital and multichannel files play untouched through Apple's player, with spatial audio on supported outputs. Elsewhere they are mixed down to stereo.
- **System media controls**: Now Playing and remote commands on macOS, System Media Transport Controls on Windows and MPRIS on Linux, with cover art served from the disk cache.

### Synced lyrics

- Lyrics fetched from your server through the OpenSubsonic `getLyricsBySongId` extension, with the classic `getLyrics` endpoint as a fallback.
- **Synced LRC lyrics** follow the song line by line; unsynced lyrics are shown as plain text.
- **Word-timed lyrics** light up letter by letter as they are sung, when the server sends word times (OpenSubsonic `songLyrics` version 2, such as Navidrome 0.63 or later) or the lyrics are Enhanced LRC.

<p align="center">
  <img src="docs/screenshots/lyrics.png" width="100%" alt="Synced lyrics following the playing song beside the Now playing artwork">
</p>

### Made to be lived in

- **Light, dark or system** theme, and an **accent color** from a palette or any `#rrggbb` value.
- **Contrast** that follows your accessibility settings, or always standard or increased.
- **Window material** that lets the desktop show through: blurred or glass on macOS, mica on Windows, blurred on Linux, or opaque everywhere.
- **Animations** that follow your accessibility settings, or always on or reduced.
- **Remember shuffle and repeat** between sessions and pick the **volume at startup**.
- **Secure by default**: authentication with salt and token (legacy password only as a fallback), and passwords stored in the OS keyring.

<p align="center">
  <img src="docs/screenshots/appearance.png" width="100%" alt="Appearance settings: theme, contrast, window material, animations and accent color">
</p>

<p align="center">
  <img src="docs/screenshots/light.png" width="100%" alt="Loom in the light theme">
</p>

## Getting started

You need a **Subsonic** or **OpenSubsonic** server you can reach, such as Navidrome, Gonic or Airsonic. On first launch Loom asks for your server URL, username and password, then opens your library.

### Install

Loom's builds are not signed yet. The commands below download them with `curl` or PowerShell instead of a browser, so the system opens the app without a Gatekeeper or SmartScreen prompt.

**macOS** (Apple Silicon and Intel) and **Linux** (x86_64):

```bash
curl -fsSL https://raw.githubusercontent.com/raloonsoc/loom/main/install.sh | sh
```

On macOS this installs `Loom.app` in `~/Applications`. On Linux it installs `loom` in `~/.local/bin` and adds Loom to your application launcher.

**Windows** (64-bit), in PowerShell:

```powershell
irm https://raw.githubusercontent.com/raloonsoc/loom/main/install.ps1 | iex
```

This downloads the Loom installer and runs it silently: Loom goes to `%LOCALAPPDATA%\Programs\Loom`, gets a Start menu and desktop shortcut, and appears in **Settings > Apps**, where you can also uninstall it. No administrator rights are needed.

Loom checks for new releases while it runs and shows **Update to X.Y.Z** in the title bar when one is out: click it and Loom installs the new version and reopens. You can also run the same command again to update. To try changes before they are released, turn on **Nightly builds** in **Settings > Updates**; those builds may be unstable, and turning it off keeps your version until a newer release. To uninstall:

```bash
curl -fsSL https://raw.githubusercontent.com/raloonsoc/loom/main/install.sh | sh -s -- --uninstall
```

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/raloonsoc/loom/main/install.ps1))) -Uninstall
```

Uninstalling keeps your servers, settings and cache (see [where Loom keeps its data](#where-loom-keeps-its-data)).

### Download manually

Every [release](https://github.com/raloonsoc/loom/releases/latest) has a download per platform:

| Platform | Download |
|---|---|
| macOS (13 or later) | `Loom-macos-universal.tar.gz` |
| Windows | `Loom-windows-x86_64-setup.exe` (installer) or `Loom-windows-x86_64.zip` (portable) |
| Linux | `Loom-linux-x86_64.tar.gz` |

A browser marks what it downloads, and the system refuses or warns about unsigned apps that carry that mark:

- **macOS** says *"Loom" is damaged and can't be opened*. Move `Loom.app` to Applications, then run `xattr -dr com.apple.quarantine /Applications/Loom.app` in Terminal.
- **Windows** says *Windows protected your PC*. Click **More info**, then **Run anyway**.

### Build from source

- **Rust** through [`rustup`](https://rustup.rs/). The nightly toolchain is pinned in [`rust-toolchain.toml`](rust-toolchain.toml) and installs automatically.
- [`just`](https://github.com/casey/just) and [`taplo`](https://taplo.tamasfe.dev/) for the development tasks.
- [`cmake`](https://cmake.org/download/) and a C compiler on your `PATH`: `loom-audio` builds the bundled `libopus` from source.
- On **Linux**, the windowing and ALSA development packages. On Debian or Ubuntu:

  ```bash
  sudo apt-get install pkg-config libwayland-dev libxkbcommon-dev libasound2-dev
  ```

```bash
git clone https://github.com/raloonsoc/loom.git loom
cd loom
cargo run --release -p loom-app
```

### Keyboard

| Action | macOS | Windows / Linux |
|---|---|---|
| Show albums | <kbd>⌘</kbd> <kbd>1</kbd> | <kbd>Ctrl</kbd> <kbd>1</kbd> |
| Show artists | <kbd>⌘</kbd> <kbd>2</kbd> | <kbd>Ctrl</kbd> <kbd>2</kbd> |
| Open settings | <kbd>⌘</kbd> <kbd>,</kbd> | <kbd>Ctrl</kbd> <kbd>,</kbd> |

Play/pause, next and previous also work from your keyboard's media keys and the OS media controls.

### Where Loom keeps its data

| What | Where |
|---|---|
| Servers, settings and metadata cache | `loom.sqlite3` in the `loom` folder of your OS config directory |
| A copy of your library | `library.sqlite3` in the `loom` folder of your OS cache directory; safe to delete |
| Covers you have seen | `covers/` in that same cache folder, up to 500 MB; safe to delete |
| Passwords | The OS keyring (on macOS, the keychain through the system `security` tool) |
| Logs | `logs/` in the same folder, rotated daily; set `LOOM_LOG=debug` for more detail |

Debug builds use a separate `loom-dev` folder and keyring entry; see [`CONTRIBUTING.md`](CONTRIBUTING.md#development-data).

## How it works

```mermaid
flowchart LR
    Server[("Subsonic /<br/>OpenSubsonic server")]
    Subsonic["loom-subsonic<br/>REST client"]
    Audio["loom-audio<br/>stream · decode · output"]
    Cache["loom-cache<br/>SQLite · covers · keyring"]
    OS["loom-os<br/>media controls"]
    UI["loom-ui<br/>Rune views"]
    App["loom-app<br/>bootstrap"]

    Server -- "library, lyrics, cover art" --> Subsonic
    Server -- "audio stream" --> Audio
    Subsonic --> UI
    Audio -- "playback events" --> UI
    Cache <--> UI
    OS <-- "now playing / media keys" --> UI
    App --> UI
```

`loom-app` wires concrete adapters into the UI at startup. The Subsonic client browses the library and builds authenticated stream and cover URLs; the audio engine reads the stream through a bounded buffer and reports state and progress over a channel; the UI renders it and mirrors it to the OS media session. Network, disk and audio work never runs on the UI thread.

## Architecture

Loom is a virtual Cargo workspace with one responsibility per crate. No `gpui` crate is allowed anywhere in the dependency graph, `rune` is only allowed in `loom-ui` and `loom-app`, and CI fails if that boundary is broken.

| Crate | Responsibility |
|---|---|
| `loom-domain` | Pure domain: typed IDs, library models, LRC lyrics, playback queue with repeat and shuffle, settings. No I/O. |
| `loom-subsonic` | Subsonic / OpenSubsonic REST client: authentication, extension negotiation, browsing, cover art, lyrics and stream URLs. |
| `loom-audio` | Native audio engine: HTTP streaming into a ring buffer, Symphonia and `libopus` decoding, resampling and `cpal` output. |
| `loom-cache` | SQLite cache with versioned migrations, disk cover art cache and OS keyring credentials. |
| `loom-os` | System media controls: Now Playing on macOS, SMTC on Windows, MPRIS on Linux. |
| `loom-ui` | Rune views, themes, keymap, virtualized lists and the persistent player bar. |
| `loom-app` | The `loom` binary: bootstrap, dependency wiring, logging and window creation. |

An Android app is being developed in [`android/`](android/) as an independent Kotlin project. It is not published yet.

An iPhone app is being developed in [`ios/`](ios/) as an independent Swift project. It is not published yet.

Architectural decisions are recorded in [`docs/adr/`](docs/adr/).

## Roadmap

The backlog lives in GitHub Issues, grouped into epics:

- **Search, favorites and playlists**
- **Scrobbling and play queue sync**, including restoring the queue on startup
- **Streaming quality and volume normalization** (transcoding, ReplayGain)
- **Discovery and ratings**: genres, decades, instant mix, artist pages
- **Safer authentication** with OpenSubsonic API keys
- **Rich OpenSubsonic metadata**: credited artists, disc titles, audio format details
- **Library extras**: folders, internet radio, podcasts, bookmarks and sharing

## Contributing

Read [`CONTRIBUTING.md`](CONTRIBUTING.md) for the issue workflow and [`AGENTS.md`](AGENTS.md) for the engineering rules. Before opening a pull request:

```bash
just format-check
just lint
cargo test --workspace
```

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Security issues are reported privately as described in [`SECURITY.md`](.github/SECURITY.md).

## License

Loom is dual-licensed under either of

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT License](LICENSE-MIT)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Loom by you, as defined in the Apache-2.0 license, shall be dual-licensed as above, without any additional terms or conditions.

Third-party assets keep their own licenses: [Inter](https://rsms.me/inter/) under the SIL Open Font License ([`assets/fonts/inter/OFL.txt`](assets/fonts/inter/OFL.txt)) and [Hugeicons](https://hugeicons.com/) under the MIT License ([`assets/icons/hugeicons/LICENSE.md`](assets/icons/hugeicons/LICENSE.md)).
