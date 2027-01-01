# 0017. Two songs meet inside one output

- Status: Accepted
- Date: 2027-01-01

## Context

Loom asked for the next song when the one playing had ended, so there was silence until it arrived. Overlapping two songs, as the phone apps do, was not possible: the output played one song, and opening another one leaves a gap. Two songs in a row can also have a different sample rate or number of channels.

## Decision

- **One output, two songs.** The audio output mixes what it plays: the song that sounds, the one that is ending and the one that waits. Each keeps its own volume normalization.
- **The next song is opened 10 seconds before it is needed**, converted to the format of the open output. If the queue, shuffle or repeat changes, it is thrown away and the new next song is opened.
- **The output decides the moment.** The next song starts once the last sound of the current one is known, not at the length the server announces. Title, progress, system controls and history change then.
- **The ends of a converted song are extended** by mirroring its first and last samples, so changing the sample rate does not leave a click where two songs meet.
- **Crossfade** is off at first and goes from 1 to 12 seconds, never longer than a third of the shorter song. The sum of both volumes keeps the same power, so there is no dip.
- **No overlap** in radio, podcasts, a repeated song, a change made by hand, and Dolby or surround songs on macOS, which play through Apple's player.
- **Saved with the other settings**, in the main database, which goes to version 22.

### Rejected alternatives

- Two outputs at once: they drift apart, and some systems do not allow it.
- Opening the next song as soon as the current one starts: it spends data on songs that are skipped.
- A separate file for the setting, so older versions could open the data: all settings are in one place.

## Consequences

- An older version of Loom cannot open the data once this one has.
- With Crossfade, a song that plays is held in memory for its seconds and half a second more: about 5 MB at 12 seconds.
- A new number of seconds applies from the next song that is opened.
- AAC files keep the silence the encoder added, between 45 and 91 ms as measured, because the decoder does not read how long it is. MP3 made by the server while it plays keeps about 20 ms at each end.
- If the next song does not arrive in time, it starts when it does, as before.
