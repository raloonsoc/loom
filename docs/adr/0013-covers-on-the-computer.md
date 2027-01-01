# 0013. Covers kept on the computer

- Status: Accepted
- Date: 2027-01-01

## Context

With the library kept on the computer (see [0012](0012-library-copy.md)), Loom opened with every name in place and every cover gray until the server answered, and gray for good without a server. Only the artwork of the system media controls was on disk.

Some servers keep the same identifier when a cover changes, so a file cannot be trusted forever.

## Decision

- **What is kept:** each cover and picture of an artist that Loom downloads, as the server sent it, in each size it was asked for. Nothing is downloaded only to keep it.
- **Where:** in `covers` in the cache folder, in one folder per server. Names are hashes of the identifier and the size. The artwork of the system media controls shares it. Signing out deletes the folder of that server, and a download that ends later does not bring it back.
- **Finding them:** the folder is listed once, in the background, before the library is shown. From then on the list is in memory, so drawing never touches the disk and keeping a cover does not read the folder again.
- **Order:** a kept cover is read at once and does not wait for the eight downloads allowed at a time. Checks use those same eight, after every download.
- **Checking:** a cover checked more than a day ago is shown, and asked for again only while it is on screen. If it is the same, only its date changes. If the server does not answer, it stays and is asked for when the server is back.
- **Limit:** 500 MB. Past it, the covers checked longest ago are deleted until 50 MB are free. What is on screen is checked every day, so those are the ones not seen for longest.
- **Damage:** files are not forced to the disk when written, because a cover that cannot be read is deleted and downloaded again.

### Rejected alternatives

- Downloading every cover in the background: thousands of requests in a row to a small server, most of them for covers nobody looks at.
- Covers inside `library.sqlite3`: the system media controls need a file, and a damaged library would take the covers with it.
- Trusting the identifier: a changed cover would never appear on servers that reuse it.

## Consequences

- A cover that changed on the server can show the old one for a moment, once.
- Without a server, only covers that were on screen before are there.
- Files written by earlier versions are deleted the first time.
