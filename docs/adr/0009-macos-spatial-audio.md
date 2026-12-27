# 0009. Spatial audio on macOS through Apple's player

- Status: Accepted
- Date: 2026-12-27

## Context

Loom decodes with Symphonia and plays through `cpal` (see [0001](0001-library-stack.md)). That path cannot decode E-AC-3, and it mixes every surround song down to stereo. macOS ships a player, `AVPlayer`, that decodes Dolby Digital, Dolby Digital Plus and Dolby Atmos and renders them spatially on built-in speakers, AirPods and surround outputs. No portable library offers that.

## Decision

- On macOS, `loom-audio` has a second playback path through `AVPlayer`, inside `Engine`. The queue and the UI do not know which path plays. Only one of the two sounds at a time.
- A song takes it when the streaming quality is Original, the song is not live, it is Dolby or has more than two channels in a container AVFoundation opens (MP4, M4A, raw AC-3 and E-AC-3, FLAC, WAVE, AIFF, CAF), and the Dolby Atmos setting allows the current output. **Automatic**, the default, allows built-in speakers, Bluetooth headphones and outputs with more than two channels. A streaming quality limit always wins.
- The server is asked for the original file (`format=raw`, no `maxBitRate`).
- `AVPlayer` never gets the server URL. It loads a custom `loom-stream` URL through `AVAssetResourceLoaderDelegate`, and Loom fetches the bytes with its own HTTP code. This keeps the authenticated URL inside Loom, keeps the same TLS and errors as the other path, and works with plain `http` servers, which App Transport Security blocks in bundled apps.
- The content type comes from the first bytes of the file, not from the suffix or the server's `Content-Type`, because a server may label MP4 as `audio/eac3`. The custom URL always ends in `.eac3`: AVFoundation rejects raw E-AC-3 without an extension, and takes the other containers under that name.
- Every `AVPlayer` call runs on the main queue, dispatched without waiting. The engine thread reads the last status the main queue published, so neither thread blocks the other.
- The engine reaches the player through the `NativePlayer` trait, so its choices are tested on every platform with a fake.
- If `AVPlayer` fails to open or play a song, Loom plays it once through the stereo path, from the same position.
- The interface says **Dolby Atmos** only when the bytes prove it: the Joint Object Coding extension in the MP4 `dec3` box or in the E-AC-3 frame header.
- Platform code lives in `cfg(target_os = "macos")` modules of `loom-audio`, with `objc2-av-foundation`, `objc2-core-media`, `objc2-foundation`, `objc2`, `block2` and `dispatch2`. `objc2-core-audio` reads the transport type of the output device, which `cpal` does not report on macOS.

### Rejected alternatives

- Giving `AVPlayer` the server URL: raw E-AC-3 from `/rest/stream` has no extension and fails to open, bundled apps block plain `http`, and the credentials would leave Loom's code.
- Allowing arbitrary loads in App Transport Security: it weakens every connection of the app.
- Decoding E-AC-3 in Loom and rendering with `AVAudioEngine`: Loom would have to feed, clock and render that engine itself, which `AVPlayer` already does.

## Consequences

- `AVPlayer` owns the buffering of these songs. Volume normalization can lower them, but cannot boost them above full scale.
- Each change to playback behavior has to hold on both paths.
- Linux and Windows keep the stereo mix and do not show the setting.
