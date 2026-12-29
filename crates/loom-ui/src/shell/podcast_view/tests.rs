use loom_audio::Command;
use loom_domain::{
    ContrastPreference, PlaybackQueue, PodcastChannel, PodcastChannelId, PodcastEpisode, Settings,
};
use rune::Runtime;

use super::rows::UNAVAILABLE_LABEL;
use super::{BACK_ID, Load, NOT_DOWNLOADED, OpenChannel, channel_row_id, episode_row_id};
use crate::Shell;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, PODCAST_CHANNEL};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const PENDING_EPISODE_INDEX: usize = 1;
const NEWEST_EPISODE: &str = "Episode 3: Futures";
const NEWEST_STREAM: &str = "stream-new";
const EPISODES_NEWEST_FIRST: [(&str, bool); 3] = [
    ("Episode 3: Futures", true),
    ("Episode 2: Present", false),
    ("Episode 1: Origins", true),
];

type Opened = (
    Runtime<Shell>,
    std::sync::Arc<ManualExecutor>,
    std::sync::Arc<FakeConnector>,
);

fn open(library: FakeLibrary) -> Opened {
    require_fixture(open_library(library, Settings::default()))
}

fn open_podcasts(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    click(runtime, LibraryView::Podcasts.entry_id());
    pump(runtime, executor);
    settle(runtime);
}

fn open_channel(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    open_podcasts(runtime, executor);
    click(runtime, &channel_row_id(0));
    pump(runtime, executor);
    settle(runtime);
}

fn played_queue(connector: &FakeConnector) -> Option<PlaybackQueue> {
    connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        })
}

#[test]
fn opening_a_show_lists_its_episodes_newest_first() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    open_channel(&mut runtime, &executor);
    let (title, episodes) = runtime.state.browser().map_or((None, None), |browser| {
        let view = &browser.extras.podcasts;
        (
            view.open.as_ref().map(|open| open.channel.title.clone()),
            view.shown_episodes(),
        )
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

#[test]
fn playing_a_downloaded_episode_queues_its_stream() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    open_channel(&mut runtime, &executor);
    click(&mut runtime, &episode_row_id(0));
    pump(&mut runtime, &executor);
    let queued = played_queue(&connector);
    let current = queued.as_ref().and_then(PlaybackQueue::current);
    assert_eq!(current.map(|track| track.id.as_ref()), Some(NEWEST_STREAM));
    assert_eq!(
        current.map(|track| track.title.as_str()),
        Some(NEWEST_EPISODE)
    );
}

#[test]
fn an_episode_not_yet_downloaded_explains_instead_of_playing() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    open_channel(&mut runtime, &executor);
    click(&mut runtime, &episode_row_id(PENDING_EPISODE_INDEX));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(played_queue(&connector), None);
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some(NOT_DOWNLOADED)
    );
}

#[test]
fn a_server_without_podcasts_hides_the_entry_and_shows_no_error() {
    let (runtime, _executor, _connector) = open(FakeLibrary::without_podcasts());
    assert!(runtime.find(LibraryView::Podcasts.entry_id()).is_none());
    assert!(runtime.state.notice.is_none());
    assert!(runtime.find(LibraryView::Albums.entry_id()).is_some());
}

#[test]
fn back_returns_to_the_show_list() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    open_channel(&mut runtime, &executor);
    click(&mut runtime, BACK_ID);
    settle(&mut runtime);
    let open = runtime
        .state
        .browser()
        .is_some_and(|browser| browser.extras.podcasts.open.is_some());
    assert!(!open);
    assert!(runtime.find(&channel_row_id(0)).is_some());
}

#[test]
fn a_late_episode_list_does_not_replace_the_show_opened_afterwards() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    open_podcasts(&mut runtime, &executor);
    executor.hold(super::PODCAST_EPISODES_TASK);
    click(&mut runtime, &channel_row_id(0));
    let other_channel = PodcastChannel {
        id: require_fixture(PodcastChannelId::try_from("pc-other").ok()),
        title: "Other Show".to_owned(),
        description: None,
        cover_art: None,
    };
    let other_episode = PodcastEpisode {
        id: require_fixture(loom_domain::PodcastEpisodeId::try_from("ep-other").ok()),
        channel: Some(other_channel.id.clone()),
        title: "Other episode".to_owned(),
        published: None,
        duration: None,
        track: None,
    };
    runtime.update(move |shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.extras.podcasts.open = Some(OpenChannel {
                channel: other_channel,
                episodes: Load::Ready(vec![other_episode]),
            });
        }
    });
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let shown = runtime.state.browser().map(|browser| {
        let view = &browser.extras.podcasts;
        (
            view.open.as_ref().map(|open| open.channel.title.clone()),
            view.shown_episodes(),
        )
    });
    assert_eq!(
        shown.as_ref().and_then(|(title, _)| title.as_deref()),
        Some("Other Show")
    );
    assert_eq!(
        shown.and_then(|(_, episodes)| episodes),
        Some(vec![("Other episode".to_owned(), false)])
    );
}

#[test]
fn refreshing_while_a_show_is_open_reloads_its_episodes() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    open_channel(&mut runtime, &executor);
    let before = runtime
        .state
        .browser()
        .and_then(|browser| browser.extras.podcasts.shown_episodes());
    executor.hold(super::PODCAST_EPISODES_TASK);
    click(&mut runtime, crate::shell::title_bar::REFRESH_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let during = runtime.state.browser().map_or((false, None), |browser| {
        let view = &browser.extras.podcasts;
        (view.episodes_loading.is_some(), view.shown_episodes())
    });
    assert!(during.0, "the refresh is waiting on the server");
    assert_eq!(during.1, before, "the old episodes stay while reloading");
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let after = runtime
        .state
        .browser()
        .and_then(|browser| browser.extras.podcasts.shown_episodes());
    assert_eq!(after, before);
}

#[test]
fn a_late_episode_list_after_going_back_is_ignored() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    open_podcasts(&mut runtime, &executor);
    executor.hold(super::PODCAST_EPISODES_TASK);
    click(&mut runtime, &channel_row_id(0));
    click(&mut runtime, BACK_ID);
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.extras.podcasts.open.is_none())
    );
}

#[test]
fn an_unavailable_episode_only_fades_with_standard_contrast() {
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let (mut runtime, executor, _connector) = require_fixture(open_library(
            FakeLibrary::default(),
            Settings {
                contrast,
                ..Settings::default()
            },
        ));
        open_channel(&mut runtime, &executor);
        let unavailable = episode_row_id(PENDING_EPISODE_INDEX);
        let faded = runtime.elements().iter().any(|element| {
            element.key.as_deref() == Some(unavailable.as_str()) && element.opacity < 1.0
        });
        assert_eq!(faded, contrast == ContrastPreference::Standard);
        assert!(
            runtime
                .elements()
                .iter()
                .any(|element| element.text.as_deref() == Some(UNAVAILABLE_LABEL))
        );
    }
}
