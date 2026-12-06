use loom_audio::Command;
use loom_domain::{PlaybackState, QueuePlacement, Track};

use super::PlayerBar;

impl PlayerBar {
    pub(in crate::app_shell) fn play_next(&mut self, tracks: Vec<Track>) {
        self.insert(tracks, QueuePlacement::Next);
    }

    pub(in crate::app_shell) fn add_to_queue(&mut self, tracks: Vec<Track>) {
        self.insert(tracks, QueuePlacement::Last);
    }

    fn insert(&mut self, tracks: Vec<Track>, placement: QueuePlacement) {
        if tracks.is_empty() {
            return;
        }
        if self.state == PlaybackState::Stopped {
            self.play(tracks, 0);
            return;
        }
        self.tracks
            .extend(tracks.iter().map(|track| (track.id.clone(), track.clone())));
        self.send(Command::Insert { tracks, placement });
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;
    use loom_audio::Command;
    use loom_domain::{AlbumId, QueuePlacement, Track};

    use crate::app_shell::player_bar::tests::{last_command, player_bar, start_first_track};
    use crate::app_shell::test_support::{FakeLibrary, open_first_album};

    const OTHER_ALBUM: &str = "album-1";

    fn other_tracks() -> Vec<Track> {
        AlbumId::try_from(OTHER_ALBUM)
            .ok()
            .and_then(|album| FakeLibrary::tracks(&album).ok())
            .unwrap_or_default()
    }

    #[gpui::test]
    fn play_next_inserts_after_the_playing_track(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "a track plays");
        let Some((opened, bar)) = started else { return };

        bar.update(cx, |bar, _| bar.play_next(other_tracks()));

        assert_eq!(
            last_command(&opened),
            Some(Command::Insert {
                tracks: other_tracks(),
                placement: QueuePlacement::Next,
            })
        );
    }

    #[gpui::test]
    fn add_to_queue_appends_to_the_playing_queue(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "a track plays");
        let Some((opened, bar)) = started else { return };

        bar.update(cx, |bar, _| bar.add_to_queue(other_tracks()));

        assert_eq!(
            last_command(&opened),
            Some(Command::Insert {
                tracks: other_tracks(),
                placement: QueuePlacement::Last,
            })
        );
    }

    #[gpui::test]
    fn queueing_with_nothing_playing_starts_the_tracks(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        let bar = player_bar(&opened, cx);
        assert!(bar.is_some(), "the library has a player");
        let Some(bar) = bar else { return };

        bar.update(cx, |bar, _| bar.add_to_queue(other_tracks()));

        let played = last_command(&opened).and_then(|command| match command {
            Command::Play(queue) => queue.current().map(|track| track.id.clone()),
            _ => None,
        });
        assert_eq!(played, other_tracks().first().map(|track| track.id.clone()));
    }
}
