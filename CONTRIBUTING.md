# Contributing to Loom

Thanks for your interest in Loom. This guide covers how work flows from an issue to a merged pull request. Engineering rules (architecture, Rust style, testing, verification) live in [`AGENTS.md`](AGENTS.md); backlog rules live in [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md). This document links to them instead of repeating them.

By participating you agree to follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Reporting Bugs and Requesting Features

- Use the **Bug report** or **Feature request** forms. Blank issues are disabled.
- Search existing issues first, including closed ones.
- Security vulnerabilities are reported privately as described in [`SECURITY.md`](.github/SECURITY.md), never in a public issue.
- Questions go through the channels in [`SUPPORT.md`](.github/SUPPORT.md).

New reports start with `S-needs-triage`. A maintainer then adds the area (`A-*`), priority (`P-*`), and platform (`O-*`) labels, or asks for more details with `S-needs-info`.

## Issue Lifecycle

```
S-needs-triage ──► triaged (A-*, P-*) ──► sub-issue of an epic ──► assigned ──► closed by PR
       │                   │
       ▼                   ▼
  S-needs-info       S-needs-design
```

- **Epics** (`C-epic`) and **tracking issues** (`C-tracking`) group work through native GitHub sub-issues.
- **Milestones** are releases (`v0.1.0`, `v0.2.0`). An issue gets a milestone only once it is committed to that release.
- **Dependencies** use native `blocked by` relationships. Before starting an issue, verify every blocker is closed:

  ```bash
  gh api repos/{owner}/{repo}/issues/N/dependencies/blocked_by --jq '.[] | select(.state == "open") | .number'
  ```

- Rejected or out-of-scope issues are closed as **not planned**; duplicates are closed as **duplicate**. No extra label is needed.

## Picking Up Work

- Look for `good first issue` or `help wanted` if you are new to the codebase.
- Comment on the issue before starting so work is not duplicated. Changes without a linked issue are only accepted for typos and trivial fixes.
- Issues labelled `S-needs-design` need an agreed approach before any code is written.

## Development Setup

1. Install Rust through `rustup`. The toolchain is pinned in `rust-toolchain.toml` and installs automatically.
2. Install [`just`](https://github.com/casey/just) and [`taplo`](https://taplo.tamasfe.dev/).
3. Install [`cmake`](https://cmake.org/download/) and a C compiler, and make sure `cmake` is on your `PATH`. `loom-audio` compiles the bundled `libopus` from source.
4. Build and run the checks:

   ```bash
   cargo check
   just release-preflight
   ```

### Development Data

Debug builds (`cargo run -p loom-app`) keep their database, logs, covers and saved password apart from an installed Loom, so you sign in once in the development build and the installed app never notices.

| | Installed Loom and `--release` builds | Debug builds |
|---|---|---|
| Folder in the OS config and cache directories | `loom` | `loom-dev` |
| Keychain service on macOS | `io.github.raloonsoc.loom` | `io.github.raloonsoc.loom.dev` |
| Keyring service on Windows and Linux | `loom` | `loom-dev` |

Builds made with `--release` use the data of the installed Loom. A `--release` build with a new migration upgrades that database, and an older installed Loom can no longer open it.

To try a migration with real data, close every Loom and work on a copy. Empty its pending scrobbles, or both copies send them. On macOS:

```bash
cd ~/Library/Application\ Support
mkdir -p loom-dev
cp loom/loom.sqlite3 loom-dev/loom.sqlite3
sqlite3 loom-dev/loom.sqlite3 'DELETE FROM pending_scrobbles;'
```

This replaces the development database. The password is not copied, so the development build asks for it again.

Logs are written to `logs/` in the same folder; set `LOOM_LOG=debug` for verbose output.

## Making Changes

1. Create a branch named `issue-<N>-<short-slug>`. One issue per branch.
2. Follow the Red → Green → Refactor cycle. For bugs, the first commit-worthy step is a failing test that reproduces the bug.
3. Keep the change scoped to the issue. Ask before large refactors, public renames, or crate boundary changes.
4. Do not add, remove, or upgrade dependencies without agreeing on it in the issue first.
5. Run the verification steps listed in [`AGENTS.md`](AGENTS.md#verification-before-finishing-a-task) for every crate you touched.
6. If the change is visible to people using Loom, describe it under `## [Unreleased]` in [`CHANGELOG.md`](CHANGELOG.md), in plain words about what they can now do or what was fixed, not how it was built. Releases publish that section as their notes.

## Commits

```
[#<N>] - <Imperative description in English>
```

Example: `[#14] - Add disk cache for album cover art`. Add a body explaining *why* when it is not obvious from the diff.

## Pull Requests

- Target `main` and fill in the pull request template, including `Closes #<N>`.
- CI (`format-check`, `lint`, `test`) must be green before review.
- State on which platforms you compiled and tested any change to platform code.

## AI Agents

Agents working on this repository read [`AGENTS.md`](AGENTS.md) (also loaded through `CLAUDE.md` and `GEMINI.md`). The same rules apply to human and agent contributions.
