use std::time::{Duration, SystemTime};

use loom_domain::{HistoryRecording, Listen, ListenEnd, Settings, TrackId};

use super::super::SettingsSection;
use super::{Opened, text_present};
use crate::ListeningHistory;
use crate::fixtures::FakeLibrary;

const RECORDING_ID: &str = "history-recording";
const CLEAR_ID: &str = "history-clear";
const CONFIRM_CLEAR_ID: &str = "history-clear-confirm";
const CANCEL_CLEAR_ID: &str = "history-clear-cancel";
const CLEARED_NOTICE: &str = "Listening history deleted";
const FAILED_NOTICE: &str = "Couldn't delete the listening history";

fn listen() -> Listen {
    let Ok(track) = TrackId::try_from("track-a") else {
        unreachable!("the track id is valid");
    };
    Listen {
        track,
        started_at: SystemTime::UNIX_EPOCH,
        heard: Duration::from_secs(90),
        length: None,
        end: ListenEnd::Other,
    }
}

fn opened_with_history() -> Opened {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    assert!(opened.connector.history.keep(&listen()).is_ok());
    opened.open_section(SettingsSection::Library);
    opened
}

#[test]
fn recording_is_turned_off_and_on_from_the_library_section() {
    let mut opened = opened_with_history();

    opened.click(RECORDING_ID);
    opened.pump();
    assert_eq!(opened.saved().history_recording, HistoryRecording::Off);

    opened.click(RECORDING_ID);
    opened.pump();
    assert_eq!(opened.saved().history_recording, HistoryRecording::On);
    assert_eq!(opened.connector.history.listens(), [listen()]);
}

#[test]
fn the_history_is_deleted_only_after_confirming() {
    let mut opened = opened_with_history();

    opened.click(CLEAR_ID);
    opened.pump();
    assert_eq!(opened.connector.history.listens(), [listen()]);

    opened.click(CONFIRM_CLEAR_ID);
    opened.pump();
    assert_eq!(opened.connector.history.listens(), []);
    assert!(text_present(&opened.runtime, CLEARED_NOTICE));
    assert!(opened.runtime.presented(CLEAR_ID).is_some());
}

#[test]
fn cancelling_keeps_the_history() {
    let mut opened = opened_with_history();

    opened.click(CLEAR_ID);
    opened.pump();
    opened.click(CANCEL_CLEAR_ID);
    opened.pump();

    assert_eq!(opened.connector.history.listens(), [listen()]);
    assert!(opened.runtime.presented(CONFIRM_CLEAR_ID).is_none());
    assert!(opened.runtime.presented(CLEAR_ID).is_some());
}

#[test]
fn a_history_that_cannot_be_deleted_says_so() {
    let mut opened = opened_with_history();
    opened.connector.history.break_down();

    opened.click(CLEAR_ID);
    opened.pump();
    opened.click(CONFIRM_CLEAR_ID);
    opened.pump();

    assert!(text_present(&opened.runtime, FAILED_NOTICE));
}
