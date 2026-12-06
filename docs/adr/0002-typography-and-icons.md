# 0002. Typography and icons

- Status: Accepted
- Date: 2026-12-04

## Context

Loom's look must be identical on macOS, Linux, and Windows. System UI fonts differ per platform and may be missing on minimal Linux installs, and GPUI loads fonts and SVG icons from bytes supplied by the app, so both are bundled. `gpui-kit` ships its own default icons, which do not match the design direction.

## Decision

- **Typography:** Inter 4.1 (`rsms/inter`, SIL OFL 1.1) is the only UI font. The static TTF instances for the weights the design uses (Regular, Medium, SemiBold, Bold) are vendored under `assets/fonts/inter/` with `OFL.txt`, embedded with `include_bytes!`, and registered at startup with `text_system().add_fonts`. Durations, timestamps, and track numbers use Inter's tabular figures (`tnum`) so they do not shift while playing.
- **Icons:** Hugeicons free set (`hugeicons/hugeicons`, `icons/`, MIT, stroke rounded) is the only icon set. Only the SVGs the UI uses are vendored under `assets/icons/hugeicons/` with the upstream `LICENSE.md`, exposed through an `IconName` enum embedded with `include_bytes!`, and served by an `AssetSource` that falls back to `gpui-kit` assets. Icons are colored through `currentColor`, so themes control their color.
- **Filled transport icons:** the player bar's play, pause, next, and previous icons are an exception to the stroke style. As in the design, they are filled so the main controls read at a glance at small sizes. They are the same stroke rounded Hugeicons glyphs with `fill="currentColor"` added to their outline paths, which the MIT license allows, so they still follow the theme color.
- **Filled favorite heart:** a starred album or track shows the heart filled, so a favorite reads apart from the outline heart offered on hover. It is the stroke rounded `favourite` glyph with `fill="currentColor"` added, like the transport icons; the outline heart stays stroke rounded.

Both follow the asset pattern of `joordih/krad-ade` (`assets.rs`, `theme/fonts.rs`). No library is added.

### Rejected alternatives

- System fonts: different metrics per platform break layouts that are tuned in one place.
- The Inter variable font: static instances avoid relying on variable-font axis support in each GPUI text backend.
- `gpui-hugeicons`: an unofficial `0.1.0` crate; vendoring the used SVGs keeps the binary small and pins exact glyphs.
- Hugeicons Pro styles: not redistributable in an open-source repository.

## Consequences

- Adding an icon means copying its SVG from upstream and adding an `IconName` variant; a test checks that every variant loads through the asset source.
- A new filled icon needs an amendment to this ADR; every other icon stays stroke rounded.
- The OFL and MIT license texts ship next to the assets and in release packages.
