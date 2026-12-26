Closes #

## Why

## What changed

## How it was verified

- Tests added or updated:
- Platforms compiled and tested: <!-- macOS / Linux / Windows, required when touching platform code -->

## Checklist

- [ ] Branch is `issue-<N>-<short-slug>` and covers a single issue
- [ ] Every behavior change has a test written first (Red → Green → Refactor)
- [ ] `just format-check` passes with the pinned nightly
- [ ] `just lint` passes with zero warnings
- [ ] `cargo test` passes for every touched crate
- [ ] `taplo fmt` applied and no `gpui` crate remains; `rune` reaches only `loom-ui` and `loom-app` (only if a `Cargo.toml` changed)
- [ ] No secrets, tokens, personal server URLs, or absolute user paths
- [ ] Commits follow `[#<N>] - <Imperative description>`
