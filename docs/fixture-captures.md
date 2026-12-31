# Fixture captures for Rune

Run this command from the workspace root on macOS, or on Linux with a usable
GPU adapter:

```sh
cargo test -p loom-ui --lib write_rune_captures -- --ignored
```

The command writes the light and dark Rune captures and their observed element
trees under the ignored `target/captures/rune/` directory.

Captures use the test-only fixtures from `crates/loom-ui/src/fixtures/`, a
1280 × 800 logical viewport at 2×, and a fixed virtual animation clock. Rune
uses the pinned `HeadlessStepper` with the test-only `AppSpec` scenes.

To add a capture for a screen, register its route in
`crates/loom-ui/src/shell/captures.rs` using the matching name from
`crates/loom-ui/src/fixtures/captures.rs`.

The check below compares the element tree and the pixels of every screen in two
fresh app instances. A pixel may vary by one color level, because the graphics
card rounds differently when a texture lands in another place:

```sh
cargo test -p loom-ui --lib shell::captures
```
