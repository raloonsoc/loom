use std::time::Duration;

use gpui_kit::{Context, Window};
use loom_audio::Command;
use loom_domain::{MediaControlRequest, PlaybackState, Track, TrackId, Volume};

use super::{MediaChanged, PlayerBar, VolumeChanged};
use crate::app_shell::media_bridge::MediaUpdate;

impl PlayerBar {
    pub(in crate::app_shell) fn handle_media_request(
        &mut self,
        request: MediaControlRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            MediaControlRequest::Play => self.send(Command::Resume),
            MediaControlRequest::Pause => self.send(Command::Pause),
            MediaControlRequest::Toggle => self.toggle(),
            MediaControlRequest::Stop => self.send(Command::Stop),
            MediaControlRequest::Next => self.send(Command::Next),
            MediaControlRequest::Previous => self.send(Command::Previous),
            MediaControlRequest::SeekTo(position) => {
                let target = self
                    .duration()
                    .map_or(position, |duration| position.min(duration));
                self.seek_from_system(target, window, cx);
            }
            MediaControlRequest::SeekBy(offset) => {
                let target = offset.apply(self.position, self.duration());
                self.seek_from_system(target, window, cx);
            }
            MediaControlRequest::SetVolume(volume) => {
                self.set_volume_from_system(volume, window, cx);
            }
        }
    }

    pub(super) fn media_key(&self) -> (Option<TrackId>, PlaybackState) {
        (self.now.clone(), self.state)
    }

    pub(super) fn media_changed(&self, cx: &mut Context<Self>) {
        cx.emit(MediaChanged(self.current().map(|track| MediaUpdate {
            track: track.clone(),
            state: self.state,
            position: self.position,
        })));
    }

    fn seek_from_system(&mut self, target: Duration, window: &mut Window, cx: &mut Context<Self>) {
        if self.current().is_none_or(Track::is_live) {
            return;
        }
        self.send(Command::Seek(target));
        self.show_position(target, window, cx);
        self.media_changed(cx);
        cx.notify();
    }

    fn set_volume_from_system(&self, volume: Volume, window: &mut Window, cx: &mut Context<Self>) {
        self.send(Command::SetVolume(volume));
        self.volume.update(cx, |slider, cx| {
            slider.set_value(f32::from(volume.percent()), window, cx);
        });
        cx.emit(VolumeChanged(volume));
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;

    use std::sync::Arc;

    use gpui_kit::TestAppContext;
    use loom_domain::{CoverArtId, NowPlaying, PlaybackEvent, SeekDirection, SeekOffset, ServerId};
    use loom_os::SEEK_STEP;

    use super::*;
    use crate::app_shell::album_detail::track_id;
    use crate::app_shell::album_grid::card_id;
    use crate::app_shell::media_bridge::MEDIA_POLL_INTERVAL;
    use crate::app_shell::player_bar::tests::{deliver, last_command};
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, MediaProbe, OpenedAlbum, SERVER_ID, click, fake_media,
        open_shell_with_media, saved_server,
    };

    const FIRST_TRACK: &str = "album-0-track-0";
    const SECOND_TRACK: &str = "album-0-track-2";
    const SECOND_TITLE: &str = "Track 2";
    const EARLY_POSITION: Duration = Duration::from_secs(4);
    const PROGRESS_TICKS: [u64; 3] = [1, 2, 3];

    fn start_with_media(cx: &mut TestAppContext) -> Option<(OpenedAlbum, MediaProbe)> {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
        let (media, probe) = fake_media();
        let (window, shell) = open_shell_with_media(
            cx,
            Arc::clone(&connector),
            &Arc::default(),
            Some(saved_server().ok()?),
            media,
        )
        .ok()?;
        cx.run_until_parked();
        click(cx, window, card_id(0))?;
        let opened = OpenedAlbum {
            window,
            shell,
            connector,
        };
        click(cx, opened.window, track_id(0))?;
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::TrackStarted(TrackId::try_from(FIRST_TRACK).ok()?),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
        Some((opened, probe))
    }

    fn request(probe: &MediaProbe, cx: &mut TestAppContext, request: MediaControlRequest) {
        probe.requests.deliver(request);
        cx.executor().advance_clock(MEDIA_POLL_INTERVAL);
        cx.run_until_parked();
    }

    fn last_published(probe: &MediaProbe) -> Option<NowPlaying> {
        probe.published.updates().pop().flatten()
    }

    #[gpui::test]
    fn a_next_request_from_the_system_advances_the_queue(cx: &mut TestAppContext) {
        let started = start_with_media(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, probe)) = started else {
            return;
        };

        request(&probe, cx, MediaControlRequest::Next);

        assert_eq!(last_command(&opened), Some(Command::Next));
    }

    #[gpui::test]
    fn a_track_change_publishes_the_new_title_and_artwork_path(cx: &mut TestAppContext) {
        let started = start_with_media(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, probe)) = started else {
            return;
        };
        let Ok(second) = TrackId::try_from(SECOND_TRACK) else {
            return;
        };

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::TrackStarted(second.clone())],
        );

        let expected_artwork = ServerId::try_from(SERVER_ID)
            .ok()
            .zip(FakeLibrary::track_cover(&second).ok())
            .map(|(server, cover): (ServerId, CoverArtId)| probe.artwork.path_for(&server, &cover));
        let published = last_published(&probe);
        assert_eq!(
            published.as_ref().map(|now| now.title.as_str()),
            Some(SECOND_TITLE)
        );
        assert_eq!(
            published.and_then(|now| now.artwork),
            expected_artwork.clone()
        );
        assert!(expected_artwork.is_some_and(|path| path.is_file()));
    }

    #[gpui::test]
    fn progress_events_are_not_forwarded_to_the_system(cx: &mut TestAppContext) {
        let started = start_with_media(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, probe)) = started else {
            return;
        };
        let before = probe.published.updates().len();

        for seconds in PROGRESS_TICKS {
            deliver(
                &opened,
                cx,
                vec![PlaybackEvent::Progress {
                    position: Duration::from_secs(seconds),
                }],
            );
        }

        assert_eq!(probe.published.updates().len(), before);
    }

    #[gpui::test]
    fn seeking_back_from_the_system_clamps_to_the_start_and_publishes_it(cx: &mut TestAppContext) {
        let started = start_with_media(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, probe)) = started else {
            return;
        };
        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::Progress {
                position: EARLY_POSITION,
            }],
        );

        request(
            &probe,
            cx,
            MediaControlRequest::SeekBy(SeekOffset {
                direction: SeekDirection::Backward,
                amount: SEEK_STEP,
            }),
        );

        assert_eq!(last_command(&opened), Some(Command::Seek(Duration::ZERO)));
        assert_eq!(
            last_published(&probe).map(|now| now.position),
            Some(Duration::ZERO)
        );
    }
}
