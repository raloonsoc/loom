# 0016. Releases are optimized across crates

- Status: Accepted
- Date: 2027-01-01

## Context

Releases were built with the usual settings of Cargo, which optimize each crate on its own and in pieces. Measured on an Apple M4, for one architecture:

| Setting | Program | Compressed | Build from nothing | Most memory while building |
|---|---|---|---|---|
| As before | 77.7 MB | 31.5 MB | 171 s | 2.5 GB |
| Thin | 77.4 MB | 31.6 MB | 204 s | 3.0 GB |
| **Thin, one unit per crate** | **61.4 MB** | **27.2 MB** | **240 s** | **3.6 GB** |
| Full, one unit per crate | 55.4 MB | 25.5 MB | 358 s | 5.1 GB |
| Thin, one unit per crate, for size | 62.7 MB | 24.4 MB | 177 s | 3.9 GB |

Opening Loom, drawing each screen and the memory do not change in a way that can be noticed with any of them. The one for size uses 17 % more of the processor to scroll the albums.

## Decision

- **Releases and nightlies** are built with thin optimization across crates and one unit per crate.
- **Only there:** the settings are in the build workflow, not in `Cargo.toml`, so a local build takes the same as before.
- **The names of the functions stay** in the program. Without them the download would be 2 MB smaller, but the report of a crash would not say where it happened.

### Rejected alternatives

- Full optimization: 9 % smaller, but it takes twice as long to build as before and needs 5 GB, too close to what the macOS machine of GitHub has.
- Ending Loom on any internal failure: Rune recovers from some of them.
- Instructions of recent processors: Loom would not open on older computers.

## Consequences

- The program is 21 % smaller and the download 14 % smaller on macOS. Windows and Linux were not measured.
- Each release takes longer to build, because joining the crates is never cached.
- A local release build is not the same program as the published one.
