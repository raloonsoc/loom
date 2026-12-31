# AGENTS.md

Engineering guide for agents working on **Loom**, a native desktop music client (Rune) compatible with Subsonic and OpenSubsonic servers (such as Navidrome, Gonic, and Airsonic). `CLAUDE.md` points here; this is the single source of these rules.

---

## Architecture

Virtual Cargo workspace: the root `Cargo.toml` has no `[package]`, only `[workspace]`, `[workspace.package]`, `[workspace.dependencies]`, and profile overrides. **One responsibility per crate:**

| Crate | Responsibility |
|---|---|
| `loom-domain` | Pure domain: typed IDs (`TrackId`, `AlbumId`, `ArtistId`, `PlaylistId`, `ServerId`), library models (artists, albums, tracks, cover art references, synced/unsynced LRC lyrics), playback queue, repeat/shuffle modes, playback state, settings, and typed app events. **No Rune, audio, or I/O dependencies.** |
| `loom-subsonic` | REST client for **Subsonic / OpenSubsonic** over `reqwest`: authentication (*salt + MD5 token* and legacy fallback), OpenSubsonic extension negotiation (`getOpenSubsonicExtensions`), library browsing, search, cover art fetching, synced lyrics, stream URL building, and scrobbling (`scrobble` / `nowPlaying`). |
| `loom-audio` | Native audio engine (`symphonia` + `cpal` or `libmpv`): HTTP streaming with ring buffering, gapless playback, crossfade, volume/ReplayGain handling, and bounded channel emission of playback state and progress events. |
| `loom-cache` | Local disk persistence: SQLite database (`rusqlite`/`sqlx`) for metadata caching, persisted playback queues, offline history, disk cover art cache (`blake3` hashing), and secure credential storage via the OS keyring (with config-folder fallback). |
| `loom-os` | Operating system integration: native media controls (MPRIS on Linux, SMTC on Windows, NowPlaying on macOS via `souvlaki`) and system media keys. |
| `loom-update` | Self-update from GitHub releases: checks the latest release, downloads the platform asset, verifies its published SHA-256 digest, swaps the installed copy (or runs the Windows installer), and relaunches Loom. |
| `loom-ui` | All Rune views, elements, actions, light/dark themes, per-platform keymap (`keymap.rs`), virtualized lists for large libraries, and the persistent player bar. |
| `loom-app` | Main binary (`loom`): bootstrap, manual dependency injection, `tracing` setup, background thread wiring, and Rune window creation. Kept thin. |

### Dependency Rules (Mandatory)

- `loom-app -> loom-ui -> {loom-domain, loom-subsonic, loom-audio, loom-cache, loom-os, loom-update}`
- `loom-app -> {loom-subsonic, loom-audio, loom-cache, loom-os, loom-update}` (instantiates concrete adapters and injects them into the UI/coordinator).
- `loom-subsonic`, `loom-audio`, `loom-cache`, `loom-os`, and `loom-update` depend only on `loom-domain`. They never depend on each other.
- `loom-domain` depends on **no workspace crate** and on none of `rune`, `gpui`, `symphonia`, `cpal`, `reqwest`, or `tokio`.
- **No `gpui` crate may appear anywhere in the dependency graph; `rune` is only allowed in `loom-ui` and `loom-app`.** No other crate may import it.
- No extra edges, no dependency cycles.

### Android App

`android/` holds the Android app (phone, Android Auto and Wear OS), an independent Gradle project in Kotlin that shares no code with the Cargo workspace (see [ADR 0010](docs/adr/0010-android-app.md)). The Rust rules below do not apply to it; [Android App Rules](#android-app-rules) do.

### iPhone App

`ios/` holds the iPhone app, an independent Xcode project in Swift that shares no code with the Cargo workspace or the Android app (see [ADR 0011](docs/adr/0011-iphone-app.md)). The Rust rules below do not apply to it; [iPhone App Rules](#iphone-app-rules) do.

### Internal Structure of `loom-ui`

The root view lives in `shell.rs` and each functional concern is a child module in `shell/` with its own `impl Shell` block (sidebar, title bar, player bar, album grid/page, artist grid/page, playlists, favorites, folders, radio, podcasts, command palette, settings, connect, scrobble sync, media bridge, update pill, window close). Children see the shell's private fields; widen visibility only to `pub(super)` for items called by sibling modules.

---

## Domain and Decisions

- Use the vocabulary in `CONTEXT.md` (when present) for type, module, and function names.
- Architectural decisions are recorded as ADRs in `docs/adr/`. Respect them; if a change would contradict an existing ADR, stop and ask before writing code.

---

## Rust Style and Idioms

### Modules and Visibility

- **`foo.rs` + `foo/` for submodules, never `foo/mod.rs`.**
- **`lib.rs` wires, it does not implement.** In split crates (`loom-domain`, `loom-ui`) it only declares modules and re-exports the public API. Small crates (`loom-os`) keep their core type and API in `lib.rs`.
- **File size:** propose splitting a file into sibling modules once it passes ~400 lines or mixes responsibilities.
- **Small public surface:** private by default, `pub(crate)` for crate internals, `pub` only for what another crate uses. Use `#[must_use]` on functions and types whose result must not be dropped.
- **One definition per type:** define each `struct` or `enum` in the lowest possible crate and re-export it upward if needed. Never mirror types across crates or round-trip through strings (`parse(&id.to_string())`).

### Naming and Documentation

- Target the `edition` in the root `Cargo.toml` and the toolchain pinned in `rust-toolchain.toml` (a pinned nightly for `rustfmt`). Do not change either without asking.
- `snake_case` for functions, modules, and variables; `UpperCamelCase` for types and traits; `SCREAMING_SNAKE_CASE` for constants. No `I` prefixes on traits, no `Impl`, `Manager`, or `Helper` suffixes.
- **All code, identifiers, file names, commit messages, and user-facing strings (labels, tooltips, toasts, dialogs) are in English** so the repository is ready for public open-source release.
- Public items carry `///` only for the `# Errors`, `# Panics`, and `# Safety` sections Clippy requires; no other rustdoc.

### Types and Modelling

- **Model the domain with the type system:** newtypes for identifiers and units (`TrackId`, `Milliseconds`, `Volume`, `ZoomFactor`), enums instead of boolean flags or string states, `Option`/`Result` instead of sentinel values. No `Box<dyn Any>` or stringly typed APIs.
- **Parse at the boundaries:** validate when constructing a type so values inside `loom-domain` are valid by construction.
- **Match on types, never strings.** Strings appear only at serialization, display, and CLI boundaries (`FromStr`/`Display`).
- **Concrete types over `serde_json::Value`:** use `Value` only for raw external payloads whose schema varies across servers, parsing immediately into typed structs/enums with `serde` at the `loom-subsonic` boundary.
- **Derive, don't hand-write:** `Debug`, `Clone`, `PartialEq`, `Eq`, `Hash`, `Default`, and `serde`.
- **Standard conversions:** use `From`, `Into`, `TryFrom`, `TryInto`, and `FromStr`. Ask before adding ad hoc `to_x`/`from_x` methods.
- **No magic values:** sizes, colors, polling intervals, cache limits, keybindings, and labels are named `const` items, enum variants, or configuration values.
- **Paths and time:** use `Path`/`PathBuf` (never joined strings) and `std::time::{Duration, Instant}` with named constants. Ask before adding an external date/time crate.

### Idiomatic Rust (No Java Patterns)

- **No getters and setters by default:** use `pub` or `pub(crate)` fields when there is no invariant to protect; use methods only when enforcing an invariant.
- **Constructors:** `new` for the common case, `Default` for sensible defaults, `with_*` or a builder only when there are many optional fields.
- **Composition over inheritance:** traits with default methods or `enum` + `match` when the set of variants is closed.
- **Traits only at real boundaries:** create a trait only when there is an I/O seam replaced in tests or at least two real implementations. No interfaces "just in case".
- **Manual dependency injection:** pass dependencies through constructors and wire everything in `loom-app`. No DI frameworks, service locators, or global mutable singletons.
- **Borrow in, own out:** take `&str`, `&[T]`, `&Path`, `impl AsRef<Path>`; return owned values.
- **Ownership over cloning:** do not sprinkle `.clone()`, `Rc<RefCell<_>>`, or `Arc<Mutex<_>>` to silence the borrow checker; redesign using IDs + maps, message passing, or `Shell` state owned by the Rune runtime.
- **Forbidden: `Mutex<()>` and `Arc<Mutex<()>>`.** A lock must explicitly guard the state it wraps.
- **Guard clauses** instead of nested `if` blocks; keep the happy path unindented.
- **Iterators and combinators** over index loops when clearer; `Cow<'_, str>` when heap allocation is only conditionally needed.

### Errors

- `thiserror` enums per crate or module boundary in library crates; `anyhow` exclusively in `loom-app` and top-level task handlers.
- Propagate with `?` and add context when crossing layers. Never silence a `Result` that matters with `let _ = ...` or `.ok()`.
- **No `.unwrap()`, `.expect()`, or `panic!` in production code.** Use `?`, `ok_or_else`, `unwrap_or_default`, or `unwrap_or_else(PoisonError::into_inner)`. `.expect()` is allowed only where the invariant is proven locally and its message states it. Tests may unwrap.

### Concurrency and I/O

- **Never block the UI thread:** audio decoding, HTTP requests, and SQLite/disk reads and writes run on the background executor or dedicated threads.
- **Never `block_on` on the UI thread or inside `async` code.** Only allowed on low-level dedicated threads (such as the audio output callback/pump or OS media listener) to send messages to a channel.
- **Run independent work concurrently** (`futures::join!`, parallel background tasks) rather than sequentially.
- **Stream, don't buffer:** remote audio streams and large payloads are consumed incrementally through bounded channels.

### Rune and Performance

- Keep Rune types out of `loom-domain`, `loom-subsonic`, `loom-audio`, `loom-cache`, and `loom-os`.
- Only depend on `rune` (not `rune-kit`) and keep views driven by `Shell` state with background work scheduled through `Background` (keeping the returned `Task` and checking owners before applying late results).
- Keep view functions free of avoidable allocations, I/O, and locks; use `virtual_rows` for large track/album libraries and `CoverCache` for decoded cover art textures.
- Never claim a performance improvement without measuring before and after (FPS monitor, traces, or benchmarks).

### Unsafe and Platform Code

- No `unsafe` unless there is no safe alternative; every `unsafe` block must have a `// SAFETY:` comment explaining why the invariants hold.
- Platform-specific code (MPRIS/SMTC/NowPlaying integration in `loom-os`, custom window controls) lives behind `#[cfg(...)]` in dedicated modules with a shared, platform-neutral interface. No scattered `cfg` attributes in domain or UI logic.
- When a change touches platform code, state in the final summary on which platforms it was compiled and tested.

### Tracing and Logging

- Use `tracing`; never use `println!` or `eprintln!` outside tests. `loom-app` writes daily-rotated logs to `logs/` in the config folder, filtered by `LOOM_LOG`.
- Use `#[tracing::instrument(skip_all, fields(...))]` on functions crossing thread or network boundaries (Subsonic requests, audio stream startup, SQLite queries), recording IDs but never credentials or personal file paths.
- Levels: `error!` (unrecoverable for that operation), `warn!` (unexpected but recoverable), `info!` (lifecycle milestones: server connected, track started), `debug!` (diagnostics), `trace!` (per-audio-chunk or per-frame detail).

### Secrets and Configuration

- Never hardcode passwords, tokens, API keys, personal server URLs, or absolute user paths.
- Never log, `Debug`-print, or include in error messages any password, Subsonic salt/token, or personal data. Types holding credentials must implement `Debug` manually and print `[REDACTED]`.

---

## Code Quality

- **Never run `cargo fmt` with the `stable` toolchain.** Always use the pinned nightly in `rust-toolchain.toml` (`just format` or `cargo fmt`).

```bash
just format              # Format Rust with pinned nightly
just format-check        # CI format check
just lint                # Strict clippy across all crates
just release-preflight   # fmt + clippy + test gates
cargo check              # Fast compile check
taplo fmt                # Format TOML files
```

- **Self-explanatory code without comments:** clarity comes from descriptive names, small focused functions, and expressive types.
- **No comments anywhere:** not in Rust, TOML, or the `justfile`. The only exceptions are `// SAFETY:` on `unsafe` blocks and the `/// # Errors`, `/// # Panics`, and `/// # Safety` sections required by Clippy.
- No commented-out code, unused imports, `#[allow(dead_code)]`, or dead code.
- Do not reformat or fix code outside the current task. Style and magic-value cleanups apply strictly to the hunks modified in your branch (`git diff HEAD --name-only`).

---

## TDD and Testing

The mandatory cycle is **Red → Green → Refactor**:

1. Write a failing test that describes the expected behavior and verify it **fails for the right reason**.
2. Write the minimal implementation to make it pass.
3. Refactor while keeping tests green and run the full verification suite.

### What to Test First

- **Bugs:** before fixing, write a test reproducing the bug. No failing test first, no fix.
- **Subsonic / OpenSubsonic client (`loom-subsonic`):** deserialization tests with real server JSON payloads (success responses, Subsonic error codes, optional OpenSubsonic fields, legacy fallbacks) and HTTP mock tests (`wiremock` / `mockito`).
- **Domain and cache (`loom-domain`, `loom-cache`):** unit tests for queue manipulation, shuffle/repeat transitions, LRC lyric parsing, SQLite migrations, and disk cover art caching.
- **Audio engine (`loom-audio`):** state machine transitions, ring buffer behavior, and sample decoding without requiring physical audio hardware.
- **UI (`loom-ui`):** headless Rune runtime interaction tests whenever view behavior or keybindings change.

### Test Location and Naming

- Unit tests live in `#[cfg(test)] mod tests` at the bottom of the relevant source file.
- Cross-module integration tests live in `<crate>/tests/<module>.rs`.
- Descriptive English names: `fn rejects_expired_subsonic_credentials()` or `fn advances_queue_to_next_track_on_end_of_stream()`.

---

## Verification Before Finishing a Task

After modifying `.rs` files, run for every touched crate (matching `just lint` and CI):

```bash
cargo fmt -p <crate> -- --check
cargo clippy -p <crate> --all-targets -- -D warnings -W clippy::pedantic \
  -W clippy::unwrap_used -W clippy::expect_used -W clippy::panic \
  -W clippy::dbg_macro -W clippy::print_stdout -W clippy::print_stderr \
  -W clippy::todo -W clippy::undocumented_unsafe_blocks
cargo test -p <crate> <test_name>
```

After modifying any `Cargo.toml`, run `taplo fmt` and `just gpui-boundary` to confirm no `gpui` crate remains and `rune` only reaches `loom-ui` and `loom-app`.

### Pre-Commit Checklist

- [ ] No secrets, tokens, or personal paths (CRITICAL)
- [ ] `taplo fmt` applied if TOML files changed
- [ ] `just format-check` passes with the pinned nightly
- [ ] `just lint` passes with zero warnings
- [ ] All new and existing tests pass; every behavior change has tests
- [ ] No `.unwrap()`, `.expect()`, `panic!`, `dbg!`, `todo!`, or commented-out code in production
- [ ] No magic numbers/strings or `#[allow(dead_code)]`
- [ ] No comments except `// SAFETY:` and `# Errors` / `# Panics` / `# Safety`
- [ ] No temporary files or debug code

---

## Android App Rules

- **Module boundaries:** `core` is plain Kotlin with no Android dependency; `player` depends on `core` and has no screens; `app` (phone) and `wear` (watch) depend on `player` and never on each other.
- **Only the library:** the app shows and plays what the server has in its library. Filter answers with `inLibrary` in `SubsonicClient`, and never filter a page before using its size as an offset or a position the server will receive.
- **Style:** official Kotlin style. Short comments are allowed when they say why, not what. Identifiers and user-facing strings are in English.
- **Errors and threads:** no `!!` without a proven invariant, and no network, disk or database work on the main thread.
- **Dependencies:** declared once in `android/gradle/libs.versions.toml`. Ask before adding, removing or upgrading one.
- **Secrets:** keystores, passwords and `local.properties` never enter the repository.
- **Tests:** same Red → Green → Refactor cycle. Logic that can be tested without a device belongs in `core`.

After modifying anything under `android/`, run from that folder:

```bash
./gradlew :core:test :player:testDebugUnitTest :app:assembleDebug :wear:assembleDebug :app:lintDebug :wear:lintDebug
```

---

## iPhone App Rules

- **Module boundaries:** `LoomCore` is plain Swift and imports no UIKit, SwiftUI or AVFoundation; the `Loom` app depends on it and holds the screens and the player.
- **Same behavior as Android:** the Android `core` and its tests are the reference for the queue, shuffle, lyrics, search and Listen now. A rule changed in one app is changed in both, or the difference is stated in the issue.
- **Only the library:** the app shows and plays what the server has in its library, and never filters a page before using its size as an offset or a position the server will receive.
- **Style:** `swift-format` with its default configuration. Short comments are allowed when they say why, not what. Identifiers and user-facing strings are in English.
- **Errors and threads:** no `try!`, `as!` or `!` without a proven invariant, and no network or disk work on the main actor.
- **Dependencies:** Apple's frameworks only. Ask before adding a package.
- **Secrets:** certificates, profiles, passwords and `Signing.local.xcconfig` never enter the repository.
- **Tests:** same Red → Green → Refactor cycle. Logic that can be tested without a simulator belongs in `LoomCore`.

After modifying anything under `ios/`, run from that folder:

```bash
xcrun swift-format lint --strict --recursive Loom LoomTests LoomCore/Package.swift LoomCore/Sources LoomCore/Tests
swift test --package-path LoomCore
xcodebuild -project Loom.xcodeproj -scheme Loom -destination 'platform=iOS Simulator,name=iPhone 17' -derivedDataPath build.noindex SWIFT_TREAT_WARNINGS_AS_ERRORS=YES test
```

Always build into `build.noindex`: Spotlight skips folders with that suffix, so the builds do not show up as installed copies of Loom.

---

## Dependencies and Environment

- External dependencies are declared once in `[workspace.dependencies]` and referenced via `.workspace = true`.
- Do not add, remove, or upgrade crates, or enable new features on existing ones, without asking first.
- Do not create or modify local editor or linter configurations in the repository (`.vscode/`, `.cursor/`, `.zed/`, `rustfmt.toml`, `clippy.toml`, `[lints]` tables, or pre-commit hooks). Clippy flags are passed via `just`. The only shared tooling files are `rust-toolchain.toml` and `justfile`; modify them only when explicitly asked.

### Leave No Leftovers

Every worktree holds its own builds, often hundreds of megabytes, and every built `Loom.app` can look like another installed copy.

- **One worktree per issue in progress.** Before creating one, run `git worktree list` and remove the `../loom-<N>` worktrees that are finished. Remove yours once its pull request is merged.
- **A worktree is finished** when its branch is merged into `origin/main`, `git status --short` is empty, and no process or other session is using it (`lsof`, recent file changes). If any of these fails, leave it and say so.
- **Remove with `git worktree remove <path>`, never with `--force` or `rm -rf`.** It also deletes files Git ignores without warning, so list them first with `git status --short --ignored` and keep anything that is not a build.
- **`ios/Config/Signing.local.xcconfig` lives in the main checkout.** Copy it from there into each new worktree that needs it, so no worktree holds the only copy.
- **One installed Loom.** Never leave test builds, old versions or database backups in `~/Applications`, `/Applications` or Loom's data folder. Put them in a temporary folder and delete them before finishing. If the user needs a backup kept, say where it is.
- **Close what you started:** quit the test copies of Loom and shut down the simulators and emulators you booted. Reuse an existing simulator instead of creating another. Leave those of other sessions alone.

---

## Backlog & Issue Workflow

The project backlog lives in **GitHub Issues** (epics and tracking issues linked through native sub-issues; **Milestones** are releases) and follows the conventions in [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md) and [`CONTRIBUTING.md`](CONTRIBUTING.md):

1. **Check dependencies first:** query native GitHub `blocked_by` relationships before starting an issue and verify all blockers are closed (`gh api repos/:owner/:repo/issues/N/dependencies/blocked_by -q '.[].number'`).
2. **Isolated branch / worktree per issue:** work on branch `issue-<N>-<short-slug>` (or an isolated worktree `../loom-<N>`, removed after the merge; see [Leave No Leftovers](#leave-no-leftovers)). Never mix multiple issues in one branch.
3. **Mandatory Plan Mode:** before writing or modifying code for an issue, explore the relevant crates, design the implementation approach, and present the plan for approval. Do not implement an issue directly without prior plan approval.
4. **TDD & Falsifiable `Done when`:** implement using Red → Green → Refactor and satisfy the observable, falsifiable `Done when` criterion in the issue.
5. **Git & PR rules:**
   - Keep changes minimal and scoped to the issue. Ask before large refactors, renaming public items, or altering crate boundaries.
   - Do not run `commit`, `push`, branch creation, or destructive git commands (`reset --hard`, `push --force`, `clean`, `stash drop`) unless explicitly asked.
   - **Commit message format:** `[#<N>] - <Imperative description in English>` (e.g., `[#14] - Add disk cache for album cover art`), with an optional body explaining *why* when not obvious.
   - **Pull Requests:** target `main`, link the issue (`Closes #<N>`), and ensure CI checks (`format-check`, `lint`, `test`) are green before merging.
