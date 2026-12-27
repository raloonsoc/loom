# 0006. Self-update from GitHub releases

- Status: Accepted, amended 2026-12-27 to add an opt-in nightly channel
- Date: 2026-12-09

## Context

Loom ships unsigned builds through GitHub releases. Without an in-app update, users keep running old builds until they rerun the install script. The update must not need a server of its own, must work without administrator rights, and must never leave a broken install behind.

## Decision

- **A dedicated crate, `loom-update`.** Fetching releases, verifying downloads and replacing the installed app are neither Subsonic (`loom-subsonic`) nor media integration (`loom-os`). Of the workspace crates it depends only on `loom-domain`, and it is injected into `loom-ui` behind the `Updater` trait by `loom-app`.
- **Source of truth:** the releases of `raloonsoc/loom`, checked every 15 minutes while Loom runs (4 of the 60 unauthenticated requests per hour GitHub allows). Drafts are never offered. Which releases count depends on the update channel, a setting:
  - **Stable** (default): `GET /repos/raloonsoc/loom/releases/latest`. Prereleases and nightlies are never offered, and a tag that is not `vMAJOR.MINOR.PATCH` is ignored.
  - **Nightly** (opt-in): the 30 most recent releases. The highest version newer than the installed one is offered, stable or nightly. Releases that cannot be read, have another kind of tag or have no asset for the platform are skipped.
- **Versions:** a nightly is `MAJOR.MINOR.PATCH-nightly.YYYYMMDD`. It sorts after every release before `MAJOR.MINOR.PATCH` and before `MAJOR.MINOR.PATCH` itself.
- **No downgrades:** only a version newer than the installed one is offered. Leaving the nightly channel keeps the installed nightly until a newer stable release exists, because a nightly may have migrated the local database and an older build may not be able to read it.
- **Nightly builds:** a scheduled workflow builds `main` once a night, only when it changed, and publishes a prerelease that is never marked latest, so stable copies and the install scripts do not see it. Only the newest 7 nightlies are kept.
- **Integrity:** an asset is installed only when its SHA-256 matches the `digest` GitHub publishes for it. An asset without a digest is never offered. HTTPS plus that digest is the whole trust chain until builds are code signed.
- **Install per platform:**
  - **Windows:** the Inno Setup installer runs silently with `/CURRENTUSER /relaunch=yes` after Loom closes; the installer closes any remaining Loom process and starts the new version. Only copies installed by the setup (with `unins000.exe` beside them) are updated; the portable zip is not.
  - **macOS:** the archive is unpacked next to the running `Loom.app` and swapped in with two renames; the new bundle is started with `open -n`.
  - **Linux:** the binary is unpacked next to the running one and renamed over it, then started.
- **Order of operations:** download, verify and swap happen in the background while Loom keeps playing. Only when they succeed does Loom save the play queue, close the window and start the new version. Any failure leaves the installed copy untouched and the update button in the title bar offers to try again.
- **Debug builds never check for updates.**

### Rejected alternatives

- A third-party updater crate: Loom only needs one GitHub API call, a digest check and a file swap, so owning that code keeps the new dependencies to `sha2`, `flate2` and `tar` and the HTTP stack on `ureq` (see [0001](0001-library-stack.md)).
- Checking on startup only: users who leave Loom open for days would never see an update.

## Consequences

- Each release must keep publishing the same asset names; renaming an asset silently stops updates for that platform.
- Someone who installed a nightly older than the newest 7 still updates, because only newer versions are needed.
- A nightly that migrates the database cannot be rolled back, so switching to nightlies is a choice the user makes knowingly.
- An install in a folder the user cannot write to (for example `/usr/bin`) fails to update and shows the retry bar.
