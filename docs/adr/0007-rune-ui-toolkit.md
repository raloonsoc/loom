# 0007. Rune UI toolkit

- Status: Accepted (implemented)
- Date: 2026-12-26

## Context

Loom's UI is built on GPUI through `gpui-kit` (see [0001](0001-library-stack.md)). Loom is porting it 1:1 to Rune, a GPU-rendered Rust UI toolkit, keeping the same design and behavior. The port grows beside the GPUI client until the cutover.

## Decision

- Rune replaces GPUI as the UI toolkit, as a 1:1 port of design and behavior. The accepted differences are text rasterization and native blur. This supersedes the `gpui-kit` row of [0001](0001-library-stack.md); the rest of ADR 0001 stands, and Rune's hot crates get the same optimized dev profile.
- Rune is pinned by git `rev`, because Rune is pre-release and its README asks for a pinned `dev` revision.
- Only the `rune` crate is used. `rune-kit` is not, because it brings its own visual design.
- The port grew in the temporary crate `loom-ui-rune`, compiling the GPUI-free modules of `loom-ui` in place through `#[path]`. At the cutover, GPUI was removed, the shared modules moved into the Rune crate, and it took over the `loom-ui` name.
- `loom-update`, `loom-audio` and `keyring` stay; Rune's updater, audio and credentials are not used.

### Rejected alternatives

- Migrating view by view inside the running window: a Rune window has one root state, so it cannot share a window with GPUI entities.
- Duplicating the shared modules: two copies would drift.

## Consequences

- Until the cutover both toolkits are in the workspace, and lint and tests compile both.
- Rune takes no pull requests, so an upstream bug is fixed through its issues or a fork.
- Dropping a Rune task does not cancel it, unlike GPUI, so results need an owner that can discard them.
- The first tasks are a go/no-go check of window chrome, materials, deferred close, virtualized covers and text input.
