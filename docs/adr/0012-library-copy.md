# 0012. A copy of the library on the computer

- Status: Accepted
- Date: 2027-01-01

## Context

Loom asked the server for the whole library each time it opened. Albums come in pages of 500, one after another, so 10,000 albums on a server that takes 200 ms to answer took 4.7 seconds, and nothing was on screen until the first answer.

An older Loom does not open a `loom.sqlite3` with a newer schema, so new tables there would stop people who go back to an earlier version.

## Decision

- **What is kept:** the albums in the order chosen, the artists, the playlists of the sidebar, the rows of Listen now and its featured album. The songs of each album are not kept.
- **Where:** `library.sqlite3` in the cache folder, apart from `loom.sqlite3`. It has one schema version and no migrations. A damaged file, or one with another version, is deleted and created again, because losing it only costs asking the server. If it cannot be created, Loom keeps the copy in memory and starts as usual.
- **Whose it is:** each list belongs to a server entry, which is one address and one user, and to the music folder chosen. Signing out deletes what is kept of that server, and an answer that arrives later does not bring it back.
- **Opening:** with a copy, Loom shows it without waiting for the network. The client connects behind, once, and every request made meanwhile waits for that connection. Without a copy, Loom connects first, as before.
- **Bringing it up to date:** the server's answer replaces each list. An equal list leaves the screen untouched. A different one keeps the row being looked at in its place. Favorites and ratings reach the copy once the server accepts them.
- **Without a server:** if it does not answer, the copy stays on screen with a notice and a **Not connected** entry in the sidebar, and Loom tries again every 10 seconds. A rejected password shows the error, as before.
- **Listen now:** the featured album stays the same all day. **On this day** comes from the kept list of albums instead of a second download. The mixes are not kept; their row holds its place until they arrive, so the rows below do not move.

### Rejected alternatives

- Tables in `loom.sqlite3`: going back to an earlier Loom would leave people without the app.
- A single serialized file: changing one favorite would rewrite the whole library.
- Asking only for what changed: Subsonic has no such request for albums.

## Consequences

- Opening Loom again takes the same with a fast and a slow server. `just wait-times` measures it.
- The first time with a server, a user or a music folder still takes what the server takes.
- Loom still asks for every album each time it opens, only behind the screen.
- Covers are not part of the copy: without a server every album shows its placeholder, and they are asked for again as soon as the server is back. Folders, radio and podcasts need the server too.
- Changing the kept columns means raising the version, which costs one slow opening.
