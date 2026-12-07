use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, TestAppContext};
use loom_audio::Command;
use loom_domain::PlaybackQueue;

use super::{NOT_DOWNLOADED, channel_row_id, episode_row_id};
use crate::app_shell::Screen;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::sidebar::LibraryView;
use crate::app_shell::test_support::{
    FakeConnector, FakeLibrary, OpenedAlbum, PODCAST_CHANNEL, click, open_shell, saved_server,
};

const NEWEST_EPISODE: &str = "Episode 3: Futures";
const NEWEST_STREAM: &str = "stream-new";
const PENDING_EPISODE_INDEX: usize = 1;
const EPISODES_NEWEST_FIRST: [(&str, bool); 3] = [
    ("Episode 3: Futures", true),
    ("Episode 2: Present", false),
    ("Episode 1: Origins", true),
];

fn open(cx: &mut TestAppContext, library: FakeLibrary) -> Option<OpenedAlbum> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let server = saved_server().ok()?;
    let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
    cx.run_until_parked();
    Some(OpenedAlbum {
        window,
        shell,
        connector,
    })
}

fn open_channel(cx: &mut TestAppContext, opened: &OpenedAlbum) {
    assert!(click(cx, opened.window, LibraryView::Podcasts.entry_id()).is_some());
    assert!(click(cx, opened.window, channel_row_id(0)).is_some());
}

fn played_queue(opened: &OpenedAlbum) -> Option<PlaybackQueue> {
    opened
        .connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        })
}

#[gpui::test]
fn opening_a_show_lists_its_episodes_newest_first(cx: &mut TestAppContext) {
    let opened = open(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    open_channel(cx, &opened);

    let (title, episodes) = cx.read(|cx| match &opened.shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => {
            let view = browser.extras.podcasts.read(cx);
            (
                view.open.as_ref().map(|open| open.channel.title.clone()),
                view.shown_episodes(),
            )
        }
        Screen::Library { .. } | Screen::Connect(_) => (None, None),
    });
    assert_eq!(title.as_deref(), Some(PODCAST_CHANNEL));
    assert_eq!(
        episodes,
        Some(
            EPISODES_NEWEST_FIRST
                .iter()
                .map(|(title, downloaded)| ((*title).to_owned(), *downloaded))
                .collect()
        )
    );
}

#[gpui::test]
fn playing_a_downloaded_episode_queues_its_stream(cx: &mut TestAppContext) {
    let opened = open(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    open_channel(cx, &opened);

    assert!(click(cx, opened.window, episode_row_id(0)).is_some());

    let queued = played_queue(&opened);
    let current = queued.as_ref().and_then(PlaybackQueue::current);
    assert_eq!(current.map(|track| track.id.as_ref()), Some(NEWEST_STREAM));
    assert_eq!(
        current.map(|track| track.title.as_str()),
        Some(NEWEST_EPISODE)
    );
}

#[gpui::test]
fn an_episode_not_yet_downloaded_explains_instead_of_playing(cx: &mut TestAppContext) {
    let opened = open(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    open_channel(cx, &opened);

    assert!(click(cx, opened.window, episode_row_id(PENDING_EPISODE_INDEX)).is_some());
    cx.run_until_parked();

    let notice = cx.read(|cx| {
        opened
            .shell
            .read(cx)
            .notice
            .as_ref()
            .map(|notice| notice.message.to_string())
    });
    assert_eq!(played_queue(&opened), None);
    assert_eq!(notice.as_deref(), Some(NOT_DOWNLOADED));
}

#[gpui::test]
fn a_server_without_podcasts_hides_the_entry(cx: &mut TestAppContext) {
    let opened = open(cx, FakeLibrary::without_podcasts());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    let shown = cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(LibraryView::Podcasts.entry_id()).is_some()
    });

    assert_eq!(shown.ok(), Some(false));
}
