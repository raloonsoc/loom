# 0006. Self-update from GitHub releases

- Status: Accepted
- Date: 2026-12-09

## Context

Loom ships unsigned builds through GitHub releases. Without an in-app update, users keep running old builds until they rerun the install script. The update must not need a server of its own, must work without administrator rights, and must never leave a broken install behind.

## Decision

- **A dedicated crate, `loom-update`.** Fetching releases, verifying downloads and replacing the installed app are neither Subsonic (`loom-subsonic`) nor media integration (`loom-os`). It depends on no workspace crate and is injected into `loom-ui` behind the `Updater` trait by `loom-app`.
- **Source of truth:** `GET /repos/raloonsoc/loom/releases/latest`, every 15 minutes while Loom runs (4 of the 60 unauthenticated requests per hour GitHub allows). Drafts and prereleases are never offered, and a tag that is not `vMAJOR.MINOR.PATCH` is ignored.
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
- An install in a folder the user cannot write to (for example `/usr/bin`) fails to update and shows the retry bar.
