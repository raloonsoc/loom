# Changelog

Everything that changes for people using Loom, release by release. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Loom uses [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.5.0] - 2027-01-01

### Added

- **Newest first in a playlist.** A button next to Shuffle puts the songs you added last at the top. Each playlist remembers its own choice on this computer, and nothing changes on your server. Play and Shuffle follow what you see.
- **Play over any cover.** Point at an album to play it without opening it. The page of an artist has its own **Play** too.
- **A heart in Now Playing** for the song that plays.
- **Crossfade.** Overlap the end of a song with the next one, from 1 to 12 seconds. It is off at first, in Settings, under Playback. Radio, podcasts and a song you skip to change at once.
- **Your library without the server.** Loom keeps your library and its covers on your computer, so you can see them when the server does not answer. Loom tells you and keeps trying. Playing still needs the server. Covers use up to 500 MB.

### Changed

- **A new look.** The window takes the colors of the cover. Album and artist pages fill it with their picture, and the sidebar and the player are pieces of glass over them. Every screen changes with it.
- **Loom opens at once.** Your home page, albums, artists and playlists appear as you last saw them, and Loom brings what is new from the server behind them, without moving your place.
- **No silence between songs.** The next song is ready before the current one ends and starts right after its last sound. AAC files may keep a very short gap.
- **Less memory and battery.** At rest Loom uses almost no processor, and with music less than half as much as before. The audio output rests after ten seconds paused. Measured on a Mac.
- **A smaller download.** On a Mac, the app takes up about a fifth less space.
- **Jump back in** is now beside the featured album, **Lyrics** comes before **Up next**, and in Search the actions of the best result are inside its card.
- **Delete a playlist** is now in its **⋯** menu.
- **The sidebar shrinks by itself** in narrow windows. Playlists without a picture show the covers of their songs in it.
- **No going back to an older version.** Once you open Loom 0.5.0, older versions can't open your data. They tell you so and leave it as it was.

## [0.4.0] - 2026-12-30

### Added

- **Daily mixes from what you listen to.** **Made for you** on the home page now builds up to four mixes from the songs in your library, using your favorites, what you finish or skip, and which artists you play together. Songs you often skip come up less. The mixes stay the same all day and change the next one. If Loom can't build them, for example because your server doesn't list all its songs, you get the same mixes as before. You also see those while a slow server is still listing its songs.
- **On repeat.** One more card in **Made for you** with the songs you played the most in the last 30 days. It appears once you have replayed a few of them.
- **Listening history that stays on your computer.** To build these, Loom now remembers for up to six months when each song was played, how long you heard it and whether you finished or skipped it. It is kept per server and is not sent anywhere. Radio and podcasts are not recorded. In Settings, under Library, you can stop recording or delete what is saved. Signing out of a server also deletes its history, and signing in again does not bring it back.
- **A sidebar you can collapse.** The button next to the page title, or ⌘B (Ctrl+B on Windows and Linux), shrinks the sidebar to its icons and playlist covers, and the page takes the freed space. Rest the pointer on an icon to see its name. Loom remembers how you left it. With reduced motion, it changes at once.
- **Increased contrast.** Text, borders, switches and sliders stand out more, and what is selected gets a border besides its background. Your accent color keeps its hue and only gets as dark or as light as it needs. By default it follows your system's accessibility settings; in Settings, under Appearance, you can also keep it always on or off. While it is on, the window stays opaque, and your choice of window comes back when you turn it off. Now Playing gets a plain background with visible lines between its parts, and lyrics no longer fade: every line stays readable and a bar marks the one being sung.
- **Windows contrast themes.** While one is on, Loom uses its colors everywhere except in covers and photos, and changes with it at once. What is selected, playing or under the pointer gets a border. The theme, the accent color and the window style of Loom have no effect meanwhile. To keep the colors of Loom, choose **Standard** or **Increased** contrast in Settings, under Appearance.
- **Now Playing split to your taste.** Drag the line between the player and the lyrics or the queue to give more room to either. The line appears when you point at it, and Loom remembers where you left it. Double-click it to go back to the automatic size.

### Changed

- **Now Playing in one piece.** With Now Playing open, the cover's colors fill the whole window without lines or darker areas between the sidebar, the title bar and the lyrics. The selected page and the search box let those colors through, and the background now moves enough to notice. It still stops when you pause, when you switch to another window and with reduced motion.
- **Now Playing fills big windows.** In full screen or a large window, the cover, the controls, the queue and the lyrics now grow with the window instead of staying small in the middle. In wide windows, the lyrics and the queue also take most of the space that was empty beside the cover, the lyrics get bigger, and the cover and its controls get wider.

### Fixed

- **A message when Loom can't start.** Loom used to close without a word when it couldn't open its data, for example after going back from a nightly to an older version. It now opens a small window that says what happened and what to do, and your data stays as it was.
- **Cover colors in light mode.** Now Playing was almost always white in light mode. The cover's colors now fill the window there too, and the text and controls over them are darker so they stay easy to read.
- **Logo in full screen on macOS.** The Loom logo no longer leaves an empty space on its left for the window buttons that full screen hides.

## [0.3.0] - 2026-12-27

### Added

- **Dolby Atmos and surround on macOS.** Atmos, Dolby Digital and multichannel songs now play with Apple's player, with spatial audio on the built-in speakers and AirPods and every channel on surround outputs. Now Playing says when a song carries Dolby Atmos. Choose **Automatic**, **Always** or **Off** in Settings, under Playback. It needs the Original streaming quality; if Apple's player can't play a song, you hear it in stereo.
- **Lyrics that light up letter by letter.** Songs whose lyrics carry word times now fill in as each word is sung. It needs a server that sends those times, such as Navidrome 0.63 or later with TTML or Enhanced LRC lyrics; other synced lyrics keep moving line by line. With reduced motion, each word lights up whole.
- **Press feedback.** Buttons, cards and covers now shrink slightly while you press them and spring back. With reduced motion, they keep their size.
- **Trackpad feedback on macOS.** A Force Touch trackpad now taps when you drag the volume to its minimum or maximum, and when you drop a song in a new place in a playlist.
- **Tooltips.** Resting the pointer on a button that only shows an icon now says what it does, with its keyboard shortcut when it has one. Titles that are cut short show their full text the same way.
- **Soft scroll edges.** Lists, pages, menus and lyrics now fade out where more content is hidden, instead of being cut off.
- **Covers that fly.** Opening an album from its cover moves the cover to the album page and back, and Now Playing does the same with the cover in the player bar. With reduced motion, nothing moves.
- **Sticky disc titles.** On an album with several discs, the title of the disc you are scrolling through now stays at the top until the next one pushes it away.
- **Reorder what plays next.** Drag a song in Up next to another place in the queue. With shuffle off, the new order stays; turning shuffle off brings back the order from before shuffling. A Force Touch trackpad on macOS taps when you drop it.
- **Updates in Settings.** A new Updates section shows the version you are running, checks for a newer one when you ask and installs it from there. Copies that can't update themselves just show their version.
- **Nightly builds, if you want them.** Turn on **Nightly builds** in Settings, under Updates, to also be offered the versions built every night from the latest changes. They may be unstable. It is off by default, and turning it off keeps the version you have until a newer release is out.

### Changed

- **Frosted panels.** Search, menus and the player bar now blur what is behind them, so titles and covers no longer show through the results.
- **Clearer settings cards.** A card that is alone in its section no longer starts with a title that looked like one more setting, and where a section has several cards, each title now sits above its card.
- **A bigger way into Now Playing.** Pressing the cover, the title or any empty space of the player bar now opens Now Playing, not just the arrow.
- **Escape closes Now Playing.** An open menu, search or text field takes Escape first. It is listed in Settings under Shortcuts.
- **A smaller output button.** In Now Playing it shows only the icon of the output, leaving more room for the volume. Rest the pointer on it to read the device name.
- **Shuffle and repeat that show when they are on.** They now use the accent color, green with the default one, with a dot underneath. Repeating one song also shows a small 1, so it no longer looks like repeating all.
- **Dimmer surrounding lyrics.** The lines around the one being sung are darker, so the current line stands out more.
- **Liquid Glass icon on macOS.** The Loom icon now has translucent rings and follows the light, dark, clear, and tinted icon styles on macOS 26 and later.

### Fixed

- **Output menu that moved with the click.** The list of outputs now opens in the same place wherever you press its button.
- **Cut focus ring in the sidebar.** The ring around the new playlist name field, and around the button that opens it, now shows on all four sides.
- **Garbled small icon on macOS.** Loom's icon no longer turns into colored stripes at small sizes, such as in the keychain prompt.
- **Lost voices in surround songs.** On stereo and mono outputs, the center and surround channels are now mixed in instead of dropped, so the voice is no longer missing. The low-frequency channel is left out, and surround songs sound a little quieter so that they never distort.
- **Dolby songs that did not play.** When Loom can't decode a song, such as one in AC-3 or E-AC-3 (Dolby Digital and most Dolby Atmos music), it now asks your server for an MP3 version and plays it in stereo, without going over your streaming quality limit. It needs a server that can convert the song; on one that can't, you see the same error as before.
- **No more keychain prompt after every update on macOS.** Loom now saves and reads your password through the `security` tool that ships with macOS, so a new version can read it without asking. A password saved by an earlier version is moved over the first time, with one last prompt at most. Other programs running as you can read it through the same tool without a prompt.

## [0.2.0] - 2026-12-27

Loom now runs on a new UI toolkit. **macOS 12 and earlier are no longer supported**: stay on 0.1.2 there and do not click **Update**.

### Added

- **Stream stall and connection drop indicators.** The player bar and Now Playing sheet now show when playback is buffering, stalled, reconnecting, or interrupted (connection lost, timed out, or server unreachable), with one-click retry and a brief **Stream resumed** confirmation when playback recovers.

### Changed

- **Rune UI toolkit.** Loom now renders its desktop interface with Rune instead of GPUI, keeping the same layout, themes, shortcuts, settings, server data, and self-update behavior.
- **macOS 13 minimum.** Loom now requires macOS 13 (Ventura) or later because Rune's Metal backend requires it.
- **Add to queue plays before the rest of the album or playlist.** Songs you add now play after the ones you already added and before the remaining tracks, and then the album or playlist continues where it was. **Play next** still puts songs right after the current one. (Known limitation: the boundary between manually queued tracks and album tracks is not persisted across restarts.)

## [0.1.2] - 2026-12-09

### Added

- **Scrolling track titles.** When a title or the Now Playing subtitle is too long for its space, it pauses briefly and then scrolls so you can read all of it. It only moves while music plays and the window is active, and it stays still if your system asks for reduced motion.
- **Arrows on Listen Now carousels.** Every row has previous and next buttons that page through its covers, so you can reach the last ones with a regular mouse.
- **Loom remembers your volume.** The player volume is kept between sessions. Muting is not: after a restart, Loom opens at the volume you had before muting.

### Changed

- **Volume in Settings.** The **Volume at startup** setting is now **Volume**. Moving it changes the player volume right away, and moving the player's volume updates it.
- **Smoother hover.** Album tiles and buttons now fade their highlight in and out instead of switching at once, without moving the text inside them.
- **Album icon.** Albums use a music disc icon instead of a photo album.

### Fixed

- **Listen Now carousels** keep their position when the page redraws, and scrolling the mouse wheel over a carousel now scrolls the page instead of the row.
- **Track list header.** The clock icon above the track durations lines up with them.

## [0.1.1] - 2026-12-09

Loom now keeps itself up to date, and on Windows it installs like any other app.

### Highlights

- **Updates from inside Loom.** When a new release is out, **Update to X.Y.Z** appears in the title bar. One click downloads it, installs it and reopens Loom on the new version, with your play queue saved.
- **A real Windows installer.** Loom shows up in **Settings > Apps**, gets Start menu and desktop shortcuts, and can be uninstalled from Windows settings. No administrator rights needed.

### Added

- **In-app updates.** While it runs, Loom checks GitHub for a new release every 15 minutes. Clicking **Update to X.Y.Z** downloads the release in the background while the music keeps playing, verifies it against the SHA-256 digest GitHub publishes, installs it, saves the play queue and relaunches Loom. If anything goes wrong, the installed copy stays as it was and the button offers **Retry**.
- **Windows installer**, `Loom-windows-x86_64-setup.exe`. It installs Loom for the current user in `%LOCALAPPDATA%\Programs\Loom`, adds Start menu and desktop shortcuts, registers Loom in **Settings > Apps**, and upgrades an existing install in place instead of adding a second entry. The PowerShell install command now downloads and runs it silently.
- **Quit shortcut**: <kbd>⌘</kbd> <kbd>Q</kbd> on macOS, <kbd>Ctrl</kbd> <kbd>Q</kbd> on Windows and Linux. Quitting saves the play queue first, just like closing the window.
- **Loom menu on macOS** with **Settings…**, **Services** and **Quit Loom**.

### Upgrading from 0.1.0

0.1.0 cannot update itself, so install 0.1.1 once with the install command for your platform (see [Install](https://github.com/raloonsoc/loom#install)). From then on, updates arrive inside Loom. On Windows the installer takes over the copy the 0.1.0 script installed, in the same folder. Your servers, settings and cache are kept.

### Known limitations

- Builds are not code signed yet. Downloading them in a browser triggers a Gatekeeper or SmartScreen warning; the install commands avoid it.
- The portable Windows zip does not update itself. Use the installer to get in-app updates.
- On Linux, in-app updates need write access to the folder Loom runs from, which is the case for the install script's `~/.local/bin`.

## [0.1.0] - 2026-12-08

The first public release of Loom: a native desktop client for Subsonic and OpenSubsonic servers such as Navidrome, Gonic and Airsonic, for macOS, Windows and Linux.

### Your library

- **Listen now** home page with a greeting, recently played albums, an album of the day, discovery shelves, albums released on this day, and mixes from your top artists.
- **Albums** as a grid or a list, sortable, with cover art cached on disk and virtualized rows for large libraries.
- **Album pages** with credited artists linked one by one, disc titles, release type and dates, and a **Filter songs** field.
- **Artists** view and **artist pages** with biography, top songs and similar artists.
- Browse by **genre**, by **decade or year**, and by **folder**, and limit the library to one music folder.
- **Favorites**, **ratings** and starred artists, synced with your server.

### Search

- **Command palette** (<kbd>⌘</kbd> <kbd>K</kbd> / <kbd>Ctrl</kbd> <kbd>K</kbd>) that searches artists, albums and songs with a top result, filters by kind, works from the keyboard, and runs queue and radio actions.
- **Lyrics search** across the lyrics of songs you have played.

### Playback

- Native audio engine with **ReplayGain** and seeking in transcoded streams.
- **Streaming quality** setting, with OpenSubsonic transcoding negotiation and Opus by default.
- **Play queue** with **Play next** and **Add to queue**, **shuffle and repeat**, synced with the server and restored on startup.
- **Instant mixes**, library shuffle, random, similar and top songs.
- **Now playing** sheet with an ambient backdrop drawn from the cover, animated track changes, **synced lyrics**, and the format of the playing track.
- **Output device picker**, keyboard playback controls, and system media controls on every platform.
- **Internet radio**, **podcasts**, and **bookmarks** that resume long tracks where you left them.

### Playlists and sharing

- Playlists in the sidebar, with create, reorder, delete and custom cover photos.
- Add songs to playlists from album pages and the action menu.
- **Share** an album or a track through your server.

### Listening history

- **Scrobbling** and now-playing reports to your server, with failed scrobbles kept and retried.

### Servers and security

- Sign in with salt and token authentication, or with an **OpenSubsonic API key**. Passwords are stored in the OS keyring.
- See the server's **scan status** and start a library scan.

### Look and feel

- Light, dark or system theme, accent colors, window materials, and animations that follow your accessibility settings.
- Page, hover and menu transitions, with decorative motion paused while the window is inactive.

### Install

- Release builds for macOS (universal), Windows (x86_64) and Linux (x86_64), with one-line install scripts.

[Unreleased]: https://github.com/raloonsoc/loom/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/raloonsoc/loom/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/raloonsoc/loom/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/raloonsoc/loom/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/raloonsoc/loom/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/raloonsoc/loom/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/raloonsoc/loom/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/raloonsoc/loom/releases/tag/v0.1.0
