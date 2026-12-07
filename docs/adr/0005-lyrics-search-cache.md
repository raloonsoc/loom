# 0005. Lyrics search cache

- Status: Accepted
- Date: 2026-12-07

## Context

The command palette has a Lyrics filter: songs whose lyrics contain the query, with the number of matching lines and the time of the first one. Neither Subsonic nor OpenSubsonic has a lyrics search endpoint, and fetching lyrics for every song on each keystroke is impossible. Lyrics search can therefore only cover lyrics stored on the user's machine, which means deciding which lyrics get stored.

## Decision

- **What is cached:** the lyrics of songs the user plays. When a track starts, the player fetches its lyrics (the same request the lyrics panel made when it was open) and keeps them in the local database. There is no background crawl of the library, so the server sees at most one lyrics request per played song.
- **Storage:** `loom-cache` keeps, per server, a small snapshot of each track (title, artist, album, cover, duration) in `cached_lyrics` and one row per lyric line in the FTS5 table `cached_lyric_lines`, with the line's start time for synced lyrics. Keeping a track's lyrics again replaces its lines; forgetting a server removes its lyrics through a trigger.
- **Search:** the palette runs the FTS5 query next to `search3` on the same background task. Each word of the query is quoted, so the user's text is never read as FTS syntax; the last word matches as a prefix while the user is still typing. Results are ranked by FTS relevance and grouped per track.
- **Playback:** choosing a lyrics result plays the song and seeks to the first matching line.

### Rejected alternatives

- Background crawl of every song's lyrics: thousands of requests on large libraries, hard to make polite to small self-hosted servers, and wasted on songs without lyrics.
- Searching only the lyrics in memory for the current session: results would vanish on restart.
- A separate search engine crate: SQLite already ships FTS5 in the bundled build Loom uses.

## Consequences

- Lyrics search finds only songs played on this machine since this version; the Lyrics chip appears only when the query matches some kept lyrics.
- Every played song costs one lyrics request even when the lyrics panel is closed.
- Plain (unsynced) lyrics are searchable but have no time to seek to, so they play from the start.
