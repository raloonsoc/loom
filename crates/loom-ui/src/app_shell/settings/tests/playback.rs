use super::*;

const SLIDER_TRACK_ID: &str = "slider-bar-container";
const FIRST_TRACK: &str = "album-0-track-0";
const HALFWAY: f32 = 0.5;
const HALF_VOLUME: u8 = 50;
const THREE_QUARTERS: f32 = 0.75;
const PREAMP_AT_THREE_QUARTERS: f32 = 6.0;

#[gpui::test]
fn the_volume_setting_changes_playback_and_is_saved_for_the_next_session(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    open_section(cx, &opened, SettingsSection::Playback);

    let dragged = cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        let track = window
            .within(VOLUME_SETTING_ID)
            .find(SLIDER_TRACK_ID)
            .bounds();
        let target = point(track.left() + track.size.width * HALFWAY, track.center().y);
        window.pointer_down(target, MouseButton::Left, cx);
        window.pointer_up(target, MouseButton::Left, cx);
    });
    assert!(dragged.is_ok(), "the volume slider can be dragged");
    cx.run_until_parked();

    let half = Volume::try_from(HALF_VOLUME).ok();
    assert_eq!(
        opened.connector.player.commands().last(),
        half.map(Command::SetVolume).as_ref()
    );
    assert_eq!(Some(saved(&settings).volume), half);

    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    let Some(restarted) = restarted else { return };
    assert_eq!(
        restarted.connector.player.commands().first(),
        half.map(Command::SetVolume).as_ref()
    );
}

#[gpui::test]
fn adjusting_the_player_bar_volume_is_saved_for_the_next_session(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(click(cx, opened.window, card_id(0)).is_some());
    assert!(click(cx, opened.window, track_id(0)).is_some());
    let Ok(first_track) = TrackId::try_from(FIRST_TRACK) else {
        return;
    };
    opened
        .connector
        .emit(PlaybackEvent::TrackStarted(first_track));
    cx.executor().advance_clock(EVENT_POLL_INTERVAL);
    cx.run_until_parked();

    let dragged = cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        let track = window.within(VOLUME_ID).find(SLIDER_TRACK_ID).bounds();
        let target = point(track.left() + track.size.width * HALFWAY, track.center().y);
        window.pointer_down(target, MouseButton::Left, cx);
        window.pointer_up(target, MouseButton::Left, cx);
    });
    assert!(dragged.is_ok(), "the player bar volume slider drags");
    cx.run_until_parked();

    let half = Volume::try_from(HALF_VOLUME).ok();
    assert_eq!(Some(saved(&settings).volume), half);

    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    let Some(restarted) = restarted else { return };
    assert_eq!(
        restarted.connector.player.commands().first(),
        half.map(Command::SetVolume).as_ref()
    );
}

#[gpui::test]
fn volume_normalization_is_saved_sent_to_the_engine_and_restored(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    open_section(cx, &opened, SettingsSection::Playback);

    assert!(click(cx, opened.window, TRACK_NORMALIZATION_ID).is_some());
    let dragged = cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        let track = window.within(PREAMP_ID).find(SLIDER_TRACK_ID).bounds();
        let target = point(
            track.left() + track.size.width * THREE_QUARTERS,
            track.center().y,
        );
        window.pointer_down(target, MouseButton::Left, cx);
        window.pointer_up(target, MouseButton::Left, cx);
    });
    assert!(dragged.is_ok(), "the preamp slider can be dragged");
    cx.run_until_parked();

    let chosen = saved(&settings).normalization;
    assert_eq!(chosen.mode, NormalizationMode::Track);
    assert!((chosen.preamp.value() - PREAMP_AT_THREE_QUARTERS).abs() < f32::EPSILON);
    assert_eq!(
        opened.connector.player.commands().last(),
        Some(&Command::SetNormalization(chosen))
    );

    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    let Some(restarted) = restarted else { return };
    assert!(
        restarted
            .connector
            .player
            .commands()
            .contains(&Command::SetNormalization(chosen))
    );

    open_section(cx, &restarted, SettingsSection::Playback);
    assert!(click(cx, restarted.window, NORMALIZATION_OFF_ID).is_some());

    assert_eq!(saved(&settings).normalization.mode, NormalizationMode::Off);
    assert_eq!(
        restarted.connector.player.commands().last(),
        Some(&Command::SetNormalization(Normalization {
            mode: NormalizationMode::Off,
            ..chosen
        }))
    );
}

#[gpui::test]
fn the_streaming_quality_is_saved_sent_to_the_engine_and_restored(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    let opus = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Opus,
    };
    let mp3 = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Mp3,
    };
    open_section(cx, &opened, SettingsSection::Playback);

    assert!(click(cx, opened.window, CAP_128_ID).is_some());
    assert_eq!(saved(&settings).stream_quality, opus);
    assert!(click(cx, opened.window, MP3_FORMAT_ID).is_some());
    assert_eq!(saved(&settings).stream_quality, mp3);

    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    let Some(restarted) = restarted else { return };
    assert!(
        restarted
            .connector
            .player
            .commands()
            .contains(&Command::SetStreamQuality(mp3))
    );

    open_section(cx, &restarted, SettingsSection::Playback);
    assert!(click(cx, restarted.window, ORIGINAL_QUALITY_ID).is_some());

    assert_eq!(saved(&settings).stream_quality, StreamQuality::Original);
    assert_eq!(
        restarted.connector.player.commands().last(),
        Some(&Command::SetStreamQuality(StreamQuality::Original))
    );
    assert_eq!(
        opened.connector.player.commands().last(),
        Some(&Command::SetStreamQuality(mp3))
    );
}

#[gpui::test]
fn remembered_shuffle_and_repeat_are_restored_on_the_next_session(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(click(cx, opened.window, card_id(0)).is_some());
    assert!(click(cx, opened.window, track_id(0)).is_some());
    let first = TrackId::try_from(FIRST_TRACK);
    assert!(first.is_ok(), "the first track id is valid");
    let Ok(first) = first else { return };
    opened.connector.emit(PlaybackEvent::TrackStarted(first));
    cx.executor().advance_clock(EVENT_POLL_INTERVAL);
    cx.run_until_parked();

    open_section(cx, &opened, SettingsSection::Playback);
    assert!(click(cx, opened.window, REMEMBER_MODES_ID).is_some());
    assert!(click(cx, opened.window, SHUFFLE_ID).is_some());
    assert!(click(cx, opened.window, REPEAT_ID).is_some());

    assert_eq!(saved(&settings).mode_memory, ModeMemory::Remember);
    assert_eq!(saved(&settings).shuffle, ShuffleMode::On);
    assert_eq!(saved(&settings).repeat, RepeatMode::All);

    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    let Some(restarted) = restarted else { return };
    let modes = cx.read(|cx| {
        restarted
            .shell
            .read(cx)
            .player_bar()
            .map(|bar| bar.read(cx).modes())
    });
    assert_eq!(
        modes,
        Some(ModesChanged {
            shuffle: ShuffleMode::On,
            repeat: RepeatMode::All,
        })
    );
}
