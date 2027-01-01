# 0015. Loom rests when nothing changes

- Status: Accepted
- Date: 2027-01-01

## Context

With nothing playing and nothing moving, Loom woke 120 times a second: the window asked the player and the system whether anything had happened, and the audio output kept running while paused. With music, a third of a processor core went to drawing the whole window again for three small bars. Each cover was held twice, by the processor and by the graphics card, and its file was held in memory too although it was already on the disk.

## Decision

- **News arrives, nobody asks for it:** the events of the player, the system controls and the background work wake the window.
- **Audio output:** it is paused after 10 seconds without playing and started again on Play. If the output cannot be paused, it keeps running as before.
- **Entrances end:** the entrance of a page is a transition, not a loop. A finished loop stays in the page and makes every later step draw the whole window.
- **While playing:** the bars of the playing mark change their opacity, which needs no new page, and the progress line moves only when it advances a thousandth of its length.
- **One copy of each cover, only on macOS:** once a cover is on the graphics card, the processor lets its copy go. What needs the pixels afterwards, the colors and the picture of a page, reads the file again.
- **Off-screen covers:** 16 MB stay on the graphics card and 128 MB more stay there for as long as the system does not need them.
- **Files in memory:** 8 MB instead of 64 MB when the covers are kept on the disk.
- **Size:** no cover is held larger than 1200 pixels, the largest one painted.
- **A hidden window keeps its covers**, so showing it again draws them at once.

### Rejected alternatives

- One copy of each cover on Windows and Linux: there the graphics card frees the off-screen covers at once, so they would come late when the window is shown again.
- Emptying the covers when the window is hidden: it frees memory nobody sees and makes the return slower.

## Consequences

- The first page after opening Loom appears in its place, without fading in.
- Opening an album takes about 3 ms more than before, and each frame of its entrance about half a millisecond more. Once in its place, a page costs the same or less.
- If macOS runs out of memory it may take the off-screen covers back. They are then read from the disk.
- With music in a large window most of the memory is the glass and the window itself, not the covers.
