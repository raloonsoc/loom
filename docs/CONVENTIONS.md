# Backlog Conventions

> Issue forms live in [`.github/ISSUE_TEMPLATE/`](../.github/ISSUE_TEMPLATE/) and labels in [`.github/labels.yml`](../.github/labels.yml).
> This document defines the rules that a form cannot express, and the rationale behind each one.
> The contributor-facing workflow lives in [`CONTRIBUTING.md`](../CONTRIBUTING.md).

## Why These Rules Exist

The value of this backlog is not the to-do list: it is that **every issue records why a decision was made that way**. Without that, whoever implements it—you three months from now, or an agent in another session—will "improve" something that was put there for a reason, and the reason will be lost.

## Planning Forms: Two Genres

| | Epic | Task |
|---|---|---|
| Answers | Why does this block exist and when is it closed? | What do I write and where? |
| `Done when` | Product outcome | Command, test, or experiment |
| Files and signatures | No | Yes |
| `⚠️` | No | Only if a real trap exists |

Forcing a single form would leave half a dozen empty fields in epics. **A form with sections left blank by default teaches everyone to ignore the entire form**, and the next issue reverts to an unstructured paragraph.

The `Approach hint` field of a task is a starting point for the plan, not a contract: the plan is designed again right before implementation, so file paths and signatures written at creation time are expected to change.

### Intake Forms: Bug Report and Feature Request

These are written by anyone, so they collect evidence (reproduction steps, platform, server) instead of rationale. They arrive with `S-needs-triage`. Once triaged, a maintainer either links them as sub-issues of an epic or rewrites the work as tasks.

### Tracking Issues: An Intermediate Level, Not a Third Genre

When an epic grows beyond roughly ten tasks, group them under **tracking issues**: children of the epic and parents of the tasks. They use the **tracking form**, which mirrors the epic form because it answers the same question at a smaller scale: why does this block exist and when is it closed? Tasks remain unchanged.

Grouping is purely hierarchical: `blocked by` links still connect tasks directly, even across different tracking blocks. Example: E4 → `E4.A`…`E4.D`.

## The Rules

### 1. The "Why" Is Mandatory, Even for Mechanical Tasks

If there seems to be no reason, there is almost always a constraint that explains it. *"Add `#[tracing::instrument(skip_all)]` on Subsonic login"* looks like a mechanical line; its real *why* is preventing credentials or session tokens from ever leaking into span fields or rotated log files.

If no real reason genuinely appears, suspect the issue before suspecting the rule: you may be slicing the work too thinly.

### 2. If the Trap and the Rationale Are the Same Thing, State It Once

In audio streaming, *"never call `block_on` on the GPUI thread because it freezes the render loop"* is both the design rationale and the implementation warning. Put it in **Why** and omit `⚠️`. Repeating the same fact in two blocks causes one of them to go stale.

### 3. `⚠️` Only When a Real Trap Exists

Adding a domain newtype like `TrackId` needs no `⚠️`: the type itself is the task. Implementing gapless playback in `loom-audio` carries real traps (ring buffer underruns at track boundaries, sample rate changes between consecutive FLAC and MP3 streams, or `cpal` callback panics).

Filling `⚠️` by habit produces invented warnings, and **an invented warning dilutes real ones**—the exact opposite of why the block exists.

### 4. `Done when` Is One Observable, **Falsifiable** Sentence

That last requirement is the strictest and most useful. A good criterion is written from the failure it prevents, not from the happy path it hopes for:
*The test fails if a Subsonic response missing optional OpenSubsonic fields causes a deserialization error instead of falling back to classic Subsonic behavior.*

**If a criterion does not describe anything that could go wrong, it checks nothing.**

For tasks involving logic, `Done when` is the first failing Red test written in TDD (see `AGENTS.md`). The issue and the TDD cycle describe the exact same verification.

Priority order when writing it:

1. **Real-world or end-to-end experiment** — *playing a 24-bit FLAC track from Navidrome and seeking mid-track updates the progress bar and OS MPRIS metadata without audio dropouts*. Tests the full chain, where desktop apps usually break.
2. **Executable command** — *`just release-preflight` passes with zero warnings*. Unambiguous, reserved for tooling and workspace tasks.
3. **System invariant** — *`cargo tree -i gpui -e normal --workspace` reaches only `loom-ui` and `loom-app`*.

Forbidden: task checklists (they get checked off while nothing works) and naming files or functions (*"`loom-subsonic/src/lyrics.rs` exists"* is not a criterion; it merely repeats the task).

### 5. Hierarchy and Dependencies Are Never Written in the Body

Link them using native GitHub **sub-issues** and **`blocked by`** relationships. Never write `Part of #N` or `Depends on:` in the issue text.

Do not duplicate derived state: if a relationship lives both in prose *and* in GitHub's dependency graph, the day an issue is reparented the prose lies silently. The dependency graph is the exact part of the backlog that must remain machine-queryable—answering *"what can I start today?"* with a query rather than reading every issue.

As a bonus, GitHub calculates epic progress automatically without anyone maintaining manual checkboxes.

**The cost:** `gh issue view` does not display these relationships directly. Query them via:

```bash
gh api repos/:owner/:repo/issues/N/dependencies/blocked_by -q '.[].number'
gh api repos/:owner/:repo/issues/N/sub_issues -q '.[].number'
```

### 6. Link to Design Docs Only When They Exist

Setting up GitHub labels or CI workflows does not come from a section of `docs/DESIGN.md` or `docs/STACK.md`. Linking them anyway is noise disguised as rigor. Omit the reference line when no design section applies.

## Labels

Labels are declared in [`.github/labels.yml`](../.github/labels.yml) and synced by the `Sync labels` workflow; labels created by hand in the UI are deleted on the next sync. Each prefix answers one question:

| Prefix | Question | Values | Cardinality |
|---|---|---|---|
| `A-` | Which part of the code? | `domain`, `subsonic`, `audio`, `cache`, `os`, `ui`, `infra`, `docs` | One or more |
| `C-` | What kind of issue? | `bug`, `feature`, `task`, `epic`, `tracking`, `performance` | Exactly one |
| `P-` | How urgent? | `critical`, `high`, `medium`, `low` | At most one, set at triage |
| `S-` | What is it waiting for? | `needs-triage`, `needs-info`, `needs-design`, `waiting-on-upstream` | At most one, removed when resolved |
| `O-` | Which platform only? | `macos`, `linux`, `windows` | Only when the issue is platform specific |

`good first issue` and `help wanted` keep GitHub's exact names because GitHub surfaces them on the repository's contribute page.

There is **no `S-blocked` label**: blocking lives in the native `blocked by` graph (rule 5). There are no `duplicate`, `invalid`, or `wontfix` labels either: use GitHub's close reasons (*duplicate*, *not planned*).

Epics and tracking issues carry the `A-` labels of their block.

## Milestones

**Milestone = release** (`v0.1.0`, `v0.2.0`), never an epic. Hierarchy lives only in sub-issues; a milestone records the separate fact of *when* something ships. An issue gets a milestone only once it is committed to that release.

## Titles

- `EN · Name` for epics (e.g., `E1 · Workspace & Subsonic Core`)
- `EN.X · Name` (`X = A, B, C…`) for tracking issues (e.g., `E3.A · Library Grid & Virtualization`)
- `N.M · Description` for tasks (e.g., `1.2 · Parse OpenSubsonic extension capabilities`)

The numeric prefix keeps the backlog sorted chronologically and structurally without relying on custom board views.
