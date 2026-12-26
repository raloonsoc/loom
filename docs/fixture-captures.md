# Fixture captures for the Rune port

Run these commands from the workspace root on macOS, or on Linux with a usable
GPU adapter. GPUI has no headless renderer on Windows, so the references cannot
be written there.

```sh
cargo test -p loom-ui --test captures -- --write-references
cargo test -p loom-ui-rune --lib write_rune_captures -- --ignored
```

The first command writes the light and dark GPUI references. The second writes
the Rune captures and checks that every Rune PNG has a same-size GPUI reference.
The files are under the ignored `target/captures/` directory.

| Directory | Contents |
| --- | --- |
| `gpui/` | Reference PNGs and observed element trees |
| `rune/` | Rune PNGs and element trees |
| `pairs/` | GPUI on the left and Rune on the right |

Both builds use the test-only fixtures from `crates/loom-ui/src/fixtures/`.
Captures use a 1280 × 800 logical viewport at 2× and a fixed virtual animation
clock. The GPUI harness runs on the main thread for native text rendering on
macOS and registers the app's Inter fonts. Rune uses the pinned
`HeadlessStepper` with the test-only `AppSpec` scenes.

GPUI references cover connect, listen now, albums, album detail, artist,
playlist, search, queue, now playing, lyrics, settings (appearance and every
other section), favorites, folders, radio, and podcasts. Rune captures cover
connect, albums (grid and list), album detail, artist, listen now (with its
greeting, featured album, mixes, recent rows, and shelves), playlist, favorites,
folders, radio, podcasts, and all six settings sections.
To add a Rune pair for a ported screen, register its route in
`crates/loom-ui-rune/src/shell/captures.rs` using the matching name from the
shared capture registry in `crates/loom-ui/src/fixtures/captures.rs`.

The checks below compare the element tree and the pixels of every screen in two
fresh app instances, and reject blank GPUI frames. Without a headless renderer
they compare only the trees and report the skip, so the GPUI pixel check never
runs on Windows. The pair images are for visual review across toolkits.

```sh
cargo test -p loom-ui --test captures
cargo test -p loom-ui-rune --lib shell::captures
```
