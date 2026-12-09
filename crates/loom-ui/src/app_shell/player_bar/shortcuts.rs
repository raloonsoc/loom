use std::time::Duration;

use gpui_kit::{App, Context, Window};
use loom_domain::{MediaControlRequest, SeekDirection, SeekOffset, Volume};

use super::{PlayerBar, volume_at};

const SEEK_STEP: Duration = Duration::from_secs(5);
const VOLUME_STEP: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_shell) enum PlayerShortcut {
    TogglePlayback,
    NextTrack,
    PreviousTrack,
    SeekForward,
    SeekBackward,
    VolumeUp,
    VolumeDown,
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
}

const fn seek(direction: SeekDirection) -> MediaControlRequest {
    MediaControlRequest::SeekBy(SeekOffset {
        direction,
        amount: SEEK_STEP,
    })
}

impl PlayerBar {
    pub(in crate::app_shell) fn run_shortcut(
        &mut self,
        shortcut: PlayerShortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let request = match shortcut {
            PlayerShortcut::TogglePlayback => MediaControlRequest::Toggle,
            PlayerShortcut::NextTrack => MediaControlRequest::Next,
            PlayerShortcut::PreviousTrack => MediaControlRequest::Previous,
            PlayerShortcut::SeekForward => seek(SeekDirection::Forward),
            PlayerShortcut::SeekBackward => seek(SeekDirection::Backward),
            PlayerShortcut::VolumeUp => {
                let percent = self
                    .current_volume(cx)
                    .percent()
                    .saturating_add(VOLUME_STEP);
                MediaControlRequest::SetVolume(Volume::try_from(percent).unwrap_or(Volume::FULL))
            }
            PlayerShortcut::VolumeDown => {
                let percent = self
                    .current_volume(cx)
                    .percent()
                    .saturating_sub(VOLUME_STEP);
                MediaControlRequest::SetVolume(Volume::try_from(percent).unwrap_or(Volume::MUTED))
            }
            PlayerShortcut::ToggleMute => {
                let volume = self.toggled_mute(cx);
                self.apply_volume(volume, window, cx);
                return;
            }
            PlayerShortcut::ToggleShuffle => {
                self.toggle_shuffle(cx);
                return;
            }
            PlayerShortcut::CycleRepeat => {
                self.cycle_repeat(cx);
                return;
            }
        };
        self.handle_media_request(request, window, cx);
    }

    fn current_volume(&self, cx: &App) -> Volume {
        volume_at(self.volume.read(cx).value().end()).unwrap_or_default()
    }

    fn toggled_mute(&mut self, cx: &App) -> Volume {
        let current = self.current_volume(cx);
        let restored = self.muted_from.take();
        if current == Volume::MUTED {
            return restored.unwrap_or_default();
        }
        self.muted_from = Some(current);
        Volume::MUTED
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;

    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext, VisualTestContext};
    use loom_audio::Command;
    use loom_domain::{PlaybackEvent, RepeatMode, Volume};

    use crate::app_shell::player_bar::tests::{
        deliver, last_command, start_first_track, start_first_track_with,
    };
    use crate::app_shell::test_support::{FakeConnector, MemorySettings, OpenedAlbum};
    use crate::keymap::{
        CYCLE_REPEAT_KEYS, FOCUS_SEARCH_KEYS, NEXT_TRACK_KEYS, PREVIOUS_TRACK_KEYS,
        SEEK_BACKWARD_KEYS, SEEK_FORWARD_KEYS, TOGGLE_MUTE_KEYS, TOGGLE_PLAYBACK_KEYS,
        TOGGLE_SHUFFLE_KEYS, VOLUME_DOWN_KEYS, VOLUME_UP_KEYS,
    };

    const PLAYED: Duration = Duration::from_secs(20);
    const FORWARD: Duration = Duration::from_secs(25);
    const BACKWARD: Duration = Duration::from_secs(15);
    const QUIETER: u8 = 95;
    const QUIETEST: u8 = 90;
    const QUIETER_STILL: u8 = 85;
    const SETTLED: Duration = Duration::from_secs(1);

    fn press(opened: &OpenedAlbum, cx: &mut TestAppContext, keys: &str) -> Option<()> {
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.press(keys, cx);
        })
        .ok()?;
        cx.run_until_parked();
        Some(())
    }

    fn volume(percent: u8) -> Option<Command> {
        Volume::try_from(percent).ok().map(Command::SetVolume)
    }

    fn start_with(cx: &mut TestAppContext, settings: &Arc<MemorySettings>) -> Option<OpenedAlbum> {
        start_first_track_with(cx, Arc::new(FakeConnector::default()), settings)
            .map(|(opened, _)| opened)
    }

    fn settle(cx: &mut TestAppContext) {
        cx.executor().advance_clock(SETTLED);
        cx.run_until_parked();
    }

    fn saved_volume(settings: &MemorySettings) -> Option<u8> {
        settings.saved().map(|saved| saved.volume.percent())
    }

    #[gpui::test]
    fn space_pauses_and_resumes_playback(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _)) = started else { return };

        press(&opened, cx, TOGGLE_PLAYBACK_KEYS);
        assert_eq!(last_command(&opened), Some(Command::Pause));

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StateChanged(
                loom_domain::PlaybackState::Paused,
            )],
        );
        press(&opened, cx, TOGGLE_PLAYBACK_KEYS);
        assert_eq!(last_command(&opened), Some(Command::Resume));
    }

    #[gpui::test]
    fn space_typed_in_the_palette_keeps_playing(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _)) = started else { return };
        let before = opened.connector.player.commands().len();

        press(&opened, cx, FOCUS_SEARCH_KEYS);
        press(&opened, cx, TOGGLE_PLAYBACK_KEYS);

        assert_eq!(opened.connector.player.commands().len(), before);
        let typed = cx.read(|cx| {
            opened
                .shell
                .read(cx)
                .command_palette()
                .map(|palette| palette.read(cx).typed(cx))
        });
        assert_eq!(typed.as_deref(), Some(" "));
    }

    #[gpui::test]
    fn arrows_with_modifiers_skip_tracks_and_seek(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _)) = started else { return };
        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::Progress { position: PLAYED }],
        );

        press(&opened, cx, SEEK_FORWARD_KEYS);
        assert_eq!(last_command(&opened), Some(Command::Seek(FORWARD)));
        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::Progress { position: PLAYED }],
        );
        press(&opened, cx, SEEK_BACKWARD_KEYS);
        assert_eq!(last_command(&opened), Some(Command::Seek(BACKWARD)));
        press(&opened, cx, NEXT_TRACK_KEYS);
        assert_eq!(last_command(&opened), Some(Command::Next));
        press(&opened, cx, PREVIOUS_TRACK_KEYS);
        assert_eq!(last_command(&opened), Some(Command::Previous));
    }

    #[gpui::test]
    fn volume_keys_step_the_volume_and_mute_restores_it(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _)) = started else { return };

        press(&opened, cx, VOLUME_DOWN_KEYS);
        assert_eq!(last_command(&opened), volume(QUIETER));
        press(&opened, cx, VOLUME_DOWN_KEYS);
        assert_eq!(last_command(&opened), volume(QUIETEST));
        press(&opened, cx, VOLUME_UP_KEYS);
        assert_eq!(last_command(&opened), volume(QUIETER));

        press(&opened, cx, TOGGLE_MUTE_KEYS);
        assert_eq!(
            last_command(&opened),
            Some(Command::SetVolume(Volume::MUTED))
        );
        press(&opened, cx, TOGGLE_MUTE_KEYS);
        assert_eq!(last_command(&opened), volume(QUIETER));
    }

    #[gpui::test]
    fn shuffle_and_repeat_keys_change_the_modes(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _)) = started else { return };

        press(&opened, cx, TOGGLE_SHUFFLE_KEYS);
        assert!(matches!(
            last_command(&opened),
            Some(Command::EnableShuffle(_))
        ));
        press(&opened, cx, CYCLE_REPEAT_KEYS);
        assert_eq!(
            last_command(&opened),
            Some(Command::SetRepeat(RepeatMode::All))
        );
    }

    #[gpui::test]
    fn muting_is_forgotten_on_restart_and_the_previous_volume_returns(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start_with(cx, &settings);
        assert!(opened.is_some(), "the first track starts");
        let Some(opened) = opened else { return };
        press(&opened, cx, VOLUME_DOWN_KEYS);
        press(&opened, cx, VOLUME_DOWN_KEYS);
        settle(cx);

        press(&opened, cx, TOGGLE_MUTE_KEYS);
        settle(cx);
        assert_eq!(saved_volume(&settings), Some(QUIETEST));

        let restarted = start_with(cx, &settings);
        assert!(restarted.is_some(), "the first track starts again");
        let Some(restarted) = restarted else { return };
        assert_eq!(
            restarted.connector.player.commands().first(),
            volume(QUIETEST).as_ref()
        );
    }

    #[gpui::test]
    fn volume_keys_save_once_the_presses_settle(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start_with(cx, &settings);
        assert!(opened.is_some(), "the first track starts");
        let Some(opened) = opened else { return };

        press(&opened, cx, VOLUME_DOWN_KEYS);
        press(&opened, cx, VOLUME_DOWN_KEYS);
        press(&opened, cx, VOLUME_DOWN_KEYS);
        assert_ne!(saved_volume(&settings), Some(QUIETER_STILL));

        settle(cx);
        assert_eq!(saved_volume(&settings), Some(QUIETER_STILL));
    }

    #[gpui::test]
    fn closing_right_after_a_volume_key_keeps_the_new_volume(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = start_with(cx, &settings);
        assert!(opened.is_some(), "the first track starts");
        let Some(opened) = opened else { return };

        press(&opened, cx, VOLUME_DOWN_KEYS);
        VisualTestContext::from_window(opened.window, cx).simulate_close();
        cx.run_until_parked();

        assert_eq!(saved_volume(&settings), Some(QUIETER));
    }
}
