# 0008. macOS keychain access

- Status: Accepted
- Date: 2026-12-27

## Context

Loom's macOS builds are signed ad hoc, with no Developer ID. macOS ties a keychain item to the code hash of such an app, so every other build, each update or nightly included, gets `errSecAuthFailed` when it reads the saved password and the user sees a prompt. An item created by `/usr/bin/security` can be read by `/usr/bin/security` without a prompt, whichever build of Loom runs it.

## Decision

- On macOS, `loom-cache` stores, reads and deletes passwords by running `/usr/bin/security`, by absolute path and without a shell. Windows and Linux keep using `keyring`.
- The secret is written to `security -i` through standard input, never as a process argument. It is stored hex encoded after a `loom-hex:` prefix, so quoting and non-ASCII text cannot change it.
- `security -i` splits lines longer than about 4 KB and stores the first part, so Loom rejects a longer command before running it. Every write is read back.
- Items use the service `io.github.raloonsoc.loom`. An item under the old `loom` service is read once with `keyring`, which returns its exact bytes, moved to the new service and deleted only after the new one has been verified.

### Rejected alternatives

- Signing with a Developer ID certificate: the right fix, but it needs a paid Apple developer account.
- Reading the old item with `security`: its output prints some passwords as hex with nothing to tell them from a password that looks like hex, and it prompts just the same.
- Creating the item with `-A`, which allows any application: it opens the password to more programs than needed.

## Consequences

- Any program running as the same user can read the password through `security` without a prompt. It stays encrypted on disk and locked with the user session. Signing Loom with a Developer ID would remove this trade-off.
- A password of roughly 2,000 bytes or more cannot be saved on macOS, and saving it fails with an error.
- Going back to a version without this change asks for the password again, because that version only reads the old service.
