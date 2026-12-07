# 0004. Date and time

- Status: Accepted
- Date: 2026-12-07

## Context

The home page needs calendar time: when an album or song was last played (the OpenSubsonic `played` field, an ISO 8601 string with an offset), a greeting that depends on the local hour, relative labels such as "YESTERDAY" or a weekday, a featured album that changes at local midnight, and release anniversaries. `std::time` only measures instants and durations: it cannot parse ISO 8601 or read the system time zone, so any answer built on it alone is wrong outside UTC.

## Decision

- **Crate:** `jiff` `1.1`, declared once in `[workspace.dependencies]` with its default features (bundled time zone database on Windows, the system `zoneinfo` elsewhere).
- **Domain:** `loom-domain` stores points in time as `jiff::Timestamp` (for example `Album::last_played` and `Track::last_played`). A timestamp has no time zone, so domain values stay comparable and independent of where Loom runs.
- **Parsing:** `loom-subsonic` parses server dates into `Timestamp` at the boundary. A missing field is `None`; an unparsable one logs a `warn!` and is also `None`, so a malformed date never fails the album or song around it.
- **Local time:** only the UI converts a `Timestamp` to the user's zone (`jiff::Zoned` with the system time zone) to pick greetings, relative labels, and the day of the featured album. Pure functions take the local date or time as an argument, so tests fix the clock and the zone.
- **Durations and timers:** elapsed times, debounces, and timeouts keep using `std::time::{Duration, Instant}`.

### Rejected alternatives

- `time`: reading the local offset fails in multithreaded programs on Unix, and Loom is always multithreaded.
- `chrono`: older API that mixes naive and zoned values in ways that are easy to misuse, with time zone support split into a separate crate.
- No crate: greetings and "yesterday" would be computed in UTC and be wrong for most users.

## Consequences

- Crates that only pass timestamps around depend on `jiff` but never on the system time zone; reading it is confined to `loom-ui`.
- Classic Subsonic servers (Gonic, Airsonic) do not send `played`, so every feature built on it must work when it is `None`.
