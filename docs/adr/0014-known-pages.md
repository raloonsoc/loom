# 0014. Pages open with what Loom already knows

- Status: Accepted
- Date: 2027-01-01

## Context

With the library and the covers on the computer (see [0012](0012-library-copy.md) and [0013](0013-covers-on-the-computer.md)), opening Loom no longer waited for the server, but every album, artist and playlist still did: 220 ms with a server that takes 200 ms to answer, each time, also for an album closed a second before.

Most of that was already on the computer. The grid knows the title, the artist and the cover of an album, and the mixes of Listen now ask for the full list of songs each time Loom opens.

## Decision

- **What is kept:** the full list of songs, and the songs of each album, artist and playlist that was opened, in `library.sqlite3`. Each song is written once, however many lists it is in. The biography, the top songs and the similar artists are kept for the artists that were opened.
- **Opening a page:** Loom shows at once what it knows and asks the server behind. An equal answer does not draw the page again. A different one replaces it and keeps the place. If the server does not answer, what is known stays.
- **An album never opened** takes its songs from the full list only if it holds as many as the album says it has. Otherwise only the title, the artist and the cover are shown until the answer arrives.
- **Top songs:** their space is reserved for an artist never opened only if the server has given top songs before, so on servers without them nothing moves.
- **Playlists:** songs are removed and moved by their position, so a playlist cannot be changed until the server has confirmed its songs.
- **Pressing Play** before the songs arrive plays them when they do.
- **Listen now and the sidebar:** the mixes are made from the kept songs as soon as they are read, and made again when the server lists them. The covers of a playlist without a picture come from its kept songs. Loom remembers whether the server offers Folders, Radio and Podcasts; an entry leaves only when the server says it does not offer it, not when it does not answer.
- **Writing:** the page is shown first and written later, in the same queue as the settings. Waiting for the disk made the first visit three times slower with a fast server.
- **Cleaning:** the songs of an album or a playlist that the server no longer lists are deleted with it, and so are the songs no list uses. Signing out deletes everything.

### Rejected alternatives

- Loading a page when the pointer is over it: it asks the server for pages nobody opens, and there is nothing left to gain once the songs are on the computer.
- Showing an incomplete list of songs of an album: Play would play only a part of it.

## Consequences

- A page can show for a moment a song that is no longer on the server.
- Loom lists 20,000 songs at most and some servers do not list them. There, an album never opened waits for the server as before.
- The songs and the mixes are seen without a server, but not played.
- The version of the file changes, so the first opening after the update asks for the whole library once. The covers stay.
