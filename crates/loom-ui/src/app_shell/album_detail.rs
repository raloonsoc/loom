use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FontFeatures, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, SharedString, StatefulInteractiveElement,
    Styled, Subscription, Task, Window, div, px,
};
use loom_domain::{Album, AlbumDetail, AlbumId, CoverArtId, Favorite, Track};

mod favorites;
mod header;
mod menus;
mod ratings;
mod release;
mod title;
mod tracks;

use super::action_menu::ActionMenu;
use super::album_tile::OpenArtist;
use super::annotation_sync::{AnnotationSync, FavoriteChanged, RatingChanged, heart_icon};
use super::cover_cache::CoverCache;
use super::player_bar::{NowPlaying, NowPlayingChanged, PlayerBar};
use crate::music_library::MusicLibrary;
use crate::theme::palette;
#[cfg(test)]
pub(super) use header::{ALBUM_HEART_ID, ARTIST_LINK_ID};
#[cfg(test)]
pub(super) use menus::ALBUM_MORE_ID;
use title::split_featuring;
#[cfg(test)]
pub(super) use tracks::track_id;

pub(super) const FILTER_ID: &str = "album-filter";
const PAGE_ID: &str = "album-page";
const FILTER_PLACEHOLDER: &str = "Filter songs";
const FEATURING_PREFIX: &str = "feat.";
const LOADING_LABEL: &str = "Loading album…";
const FAILED_LABEL: &str = "Couldn't load this album from the server.";
const SUMMARY_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const MINUTES_SUFFIX: &str = "min";
const TABULAR_FIGURES: &str = "tnum";
const SECONDS_PER_MINUTE: u64 = 60;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const STATUS_SIZE: f32 = 15.0;

struct TrackRow {
    number: SharedString,
    title: SharedString,
    featuring: Option<SharedString>,
    duration: SharedString,
    search: String,
}

struct LoadedAlbum {
    album: Album,
    id: AlbumId,
    favorite: Favorite,
    title: SharedString,
    eyebrow: SharedString,
    artist_cover: Option<CoverArtId>,
    details: SharedString,
    cover_art: Option<CoverArtId>,
    tracks: Vec<Track>,
    rows: Vec<TrackRow>,
}

impl From<AlbumDetail> for LoadedAlbum {
    fn from(detail: AlbumDetail) -> Self {
        let rows = detail
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let (title, featuring) = split_featuring(&track.title);
                TrackRow {
                    number: track
                        .track_number
                        .map_or_else(|| (index + 1).to_string(), |number| number.to_string())
                        .into(),
                    title: title.to_owned().into(),
                    featuring: featuring
                        .map(|artists| format!("{FEATURING_PREFIX} {artists}").into()),
                    duration: track
                        .duration
                        .map_or_else(String::new, format_duration)
                        .into(),
                    search: track.title.to_lowercase(),
                }
            })
            .collect();

        Self {
            id: detail.album.id.clone(),
            favorite: detail.album.favorite,
            title: detail.album.name.clone().into(),
            eyebrow: release::eyebrow(&detail.album.metadata).into(),
            artist_cover: None,
            details: details(&detail).into(),
            cover_art: detail.album.cover_art.clone(),
            album: detail.album,
            tracks: detail.tracks,
            rows,
        }
    }
}

enum AlbumState {
    Loading,
    Ready(Box<LoadedAlbum>),
    Failed,
}

pub(super) struct AlbumPage {
    scroll: ScrollHandle,
    id: AlbumId,
    library: Arc<dyn MusicLibrary>,
    state: AlbumState,
    covers: Entity<CoverCache>,
    annotations: Entity<AnnotationSync>,
    player: Option<Entity<PlayerBar>>,
    menu: Option<Entity<ActionMenu>>,
    filter: Entity<InputState>,
    visible: Vec<usize>,
    now_playing: Option<NowPlaying>,
    tabular: FontFeatures,
    loading: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<OpenArtist> for AlbumPage {}

impl AlbumPage {
    pub(super) fn new(
        id: AlbumId,
        library: &Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        annotations: Entity<AnnotationSync>,
        player: Option<Entity<PlayerBar>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let loading = Self::load(id.clone(), Arc::clone(library), cx);
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(FILTER_PLACEHOLDER));
        let mut subscriptions = vec![
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.subscribe(&annotations, |page, _, change: &FavoriteChanged, cx| {
                page.apply_favorite(change, cx);
            }),
            cx.subscribe(&annotations, |page, _, change: &RatingChanged, cx| {
                page.apply_rating(change, cx);
            }),
            cx.subscribe(&filter, |page, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    page.refresh_visible(cx);
                }
            }),
        ];
        subscriptions.extend(player.as_ref().map(|player| {
            cx.subscribe(player, |page, _, NowPlayingChanged(now), cx| {
                page.now_playing.clone_from(now);
                cx.notify();
            })
        }));
        let now_playing = player
            .as_ref()
            .and_then(|player| player.read(cx).now_playing());

        Self {
            scroll: ScrollHandle::new(),
            id,
            library: Arc::clone(library),
            state: AlbumState::Loading,
            covers,
            annotations,
            player,
            menu: None,
            filter,
            visible: Vec::new(),
            now_playing,
            tabular: FontFeatures(Arc::new(vec![(TABULAR_FIGURES.into(), 1)])),
            loading,
            _subscriptions: subscriptions,
        }
    }

    fn load(album: AlbumId, loader: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |page, cx| {
            let album_loader = Arc::clone(&loader);
            let result = cx
                .background_spawn(async move { album_loader.album(&album) })
                .await;
            let (state, artist) = match result {
                Ok(detail) => {
                    let artist = detail.album.artists.primary_id().cloned();
                    (AlbumState::Ready(Box::new(detail.into())), artist)
                }
                Err(error) => {
                    tracing::warn!(%error, "could not load the album");
                    (AlbumState::Failed, None)
                }
            };
            if page
                .update(cx, |page, cx| {
                    page.show_album(state, cx);
                })
                .is_err()
            {
                tracing::debug!("the album page closed before the album loaded");
                return;
            }
            let Some(artist) = artist else {
                return;
            };
            let result = cx
                .background_spawn(async move { loader.artist(&artist) })
                .await;
            let cover = match result {
                Ok(detail) => detail.artist.cover_art,
                Err(error) => {
                    tracing::warn!(%error, "could not load the album's artist");
                    return;
                }
            };
            if page
                .update(cx, |page, cx| page.show_artist_cover(cover, cx))
                .is_err()
            {
                tracing::debug!("the album page closed before the artist loaded");
            }
        })
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        self.loading = Self::load(self.id.clone(), Arc::clone(&self.library), cx);
    }

    fn show_album(&mut self, state: AlbumState, cx: &mut Context<Self>) {
        let previous = std::mem::replace(&mut self.state, state);
        match (&mut self.state, previous) {
            (AlbumState::Failed, AlbumState::Ready(shown)) => self.state = AlbumState::Ready(shown),
            (AlbumState::Ready(loaded), AlbumState::Ready(shown)) => {
                loaded.artist_cover = shown.artist_cover;
            }
            _ => {}
        }
        self.refresh_visible(cx);
    }

    pub(super) fn title(&self) -> Option<SharedString> {
        match &self.state {
            AlbumState::Ready(album) => Some(album.title.clone()),
            AlbumState::Loading | AlbumState::Failed => None,
        }
    }

    pub(super) fn filter(&self) -> Option<&Entity<InputState>> {
        matches!(self.state, AlbumState::Ready(_)).then_some(&self.filter)
    }

    #[cfg(test)]
    pub(super) fn track_count(&self) -> usize {
        match &self.state {
            AlbumState::Ready(album) => album.tracks.len(),
            AlbumState::Loading | AlbumState::Failed => 0,
        }
    }

    fn is_playing(&self, index: usize) -> bool {
        let AlbumState::Ready(album) = &self.state else {
            return false;
        };
        self.now_playing.as_ref().is_some_and(|now| {
            album
                .tracks
                .get(index)
                .is_some_and(|track| track.id == now.track)
        })
    }

    fn show_artist_cover(&mut self, cover: Option<CoverArtId>, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &mut self.state else {
            return;
        };
        album.artist_cover = cover;
        cx.notify();
    }

    fn refresh_visible(&mut self, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &self.state else {
            return;
        };
        let query = self.filter.read(cx).value().trim().to_lowercase();
        self.visible = album
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.search.contains(&query))
            .map(|(index, _)| index)
            .collect();
        cx.notify();
    }

    fn play_from(&self, index: usize, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &self.state else {
            return;
        };
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        let tracks = album.tracks.clone();
        player.update(cx, |player, _| player.play(tracks, index));
    }

    fn shuffle(&self, cx: &mut Context<Self>) {
        let AlbumState::Ready(album) = &self.state else {
            return;
        };
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        let tracks = album.tracks.clone();
        player.update(cx, |player, cx| player.play_shuffled(tracks, cx));
    }

    fn render_status(message: &'static str, cx: &App) -> AnyElement {
        div()
            .text_size(px(STATUS_SIZE))
            .text_color(palette(cx).muted_text)
            .child(message)
            .into_any_element()
    }
}

impl Render for AlbumPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.state {
            AlbumState::Loading => Self::render_status(LOADING_LABEL, cx),
            AlbumState::Failed => Self::render_status(FAILED_LABEL, cx),
            AlbumState::Ready(album) => div()
                .flex()
                .flex_col()
                .child(self.render_header(album, cx))
                .child(self.render_tracks(album, cx))
                .into_any_element(),
        };

        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .bg(palette(cx).surface)
            .child(body)
    }
}

pub(super) fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}

fn details(detail: &AlbumDetail) -> String {
    let songs = detail.tracks.len();
    let noun = if songs == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    let minutes = detail
        .tracks
        .iter()
        .filter_map(|track| track.duration)
        .sum::<Duration>()
        .as_secs()
        .div_ceil(SECONDS_PER_MINUTE);
    let counts = format!("{songs} {noun}, {minutes} {MINUTES_SUFFIX}");

    let album = &detail.album;
    album
        .year
        .map(|year| year.to_string())
        .into_iter()
        .chain(release::original_release(album))
        .chain([counts])
        .chain(release::record_labels(&album.metadata))
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;
    use loom_audio::Command;
    use loom_domain::{AlbumId, PlaybackQueue};

    use gpui_kit::test::TestWindowExt;
    use loom_domain::{PlaybackEvent, PlaybackState, ShuffleMode, TrackId};

    use super::header::{PLAY_ID, SHUFFLE_ID};
    use super::*;
    use crate::app_shell::player_bar::EVENT_POLL_INTERVAL;
    use crate::app_shell::test_support::{
        FEATURED_ARTIST, FEATURING_TRACK, FakeLibrary, OpenedAlbum, TRACKS_PER_ALBUM, click,
        open_first_album,
    };

    const FIRST_ALBUM: &str = "album-0";
    const THIRD_TRACK: usize = 2;
    const LAST_TRACK: usize = TRACKS_PER_ALBUM - 1;
    const LAST_TRACK_QUERY: &str = "track 4";

    fn page(opened: &OpenedAlbum, cx: &TestAppContext) -> Option<Entity<AlbumPage>> {
        opened.album_page(cx)
    }

    fn type_filter(opened: &OpenedAlbum, cx: &mut TestAppContext, text: &str) -> bool {
        let typed = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.click(FILTER_ID, cx);
            window.input(text, cx);
        });
        cx.run_until_parked();
        typed.is_ok()
    }

    fn last_play(opened: &OpenedAlbum) -> Option<PlaybackQueue> {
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
    fn featuring_artists_show_apart_from_the_title(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(page) = opened.and_then(|opened| page(&opened, cx)) else {
            return;
        };

        let row = cx.read(|cx| match &page.read(cx).state {
            AlbumState::Ready(album) => album
                .rows
                .get(FEATURING_TRACK)
                .map(|row| (row.title.clone(), row.featuring.clone())),
            AlbumState::Loading | AlbumState::Failed => None,
        });

        assert_eq!(
            row,
            Some((
                SharedString::from(format!("Track {FEATURING_TRACK}")),
                Some(SharedString::from(format!("feat. {FEATURED_ARTIST}")))
            ))
        );
    }

    #[gpui::test]
    fn only_the_playing_track_is_highlighted(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, track_id(THIRD_TRACK)).is_some());
        let started = TrackId::try_from(format!("{FIRST_ALBUM}-track-{THIRD_TRACK}"));
        assert!(started.is_ok(), "the track id is valid");
        for event in started
            .into_iter()
            .map(PlaybackEvent::TrackStarted)
            .chain([PlaybackEvent::StateChanged(PlaybackState::Playing)])
        {
            opened.connector.emit(event);
        }
        cx.executor().advance_clock(EVENT_POLL_INTERVAL);
        cx.run_until_parked();

        let highlighted = page(&opened, cx).map(|page| {
            cx.read(|cx| {
                (0..TRACKS_PER_ALBUM)
                    .filter(|&index| page.read(cx).is_playing(index))
                    .collect::<Vec<_>>()
            })
        });

        assert_eq!(highlighted, Some(vec![THIRD_TRACK]));
    }

    #[gpui::test]
    fn filtering_keeps_matching_tracks_and_plays_the_clicked_one(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(type_filter(&opened, cx, LAST_TRACK_QUERY));
        let visible = page(&opened, cx).map(|page| cx.read(|cx| page.read(cx).visible.clone()));
        assert_eq!(visible, Some(vec![LAST_TRACK]));

        assert!(click(cx, opened.window, track_id(0)).is_some());

        assert_eq!(last_play(&opened), expected_queue(LAST_TRACK));
    }

    #[gpui::test]
    fn shuffle_plays_the_album_with_shuffle_on(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, SHUFFLE_ID).is_some());

        let queue = last_play(&opened);
        assert_eq!(
            queue.as_ref().map(PlaybackQueue::shuffle_mode),
            Some(ShuffleMode::On)
        );
        assert_eq!(
            queue.map(|queue| queue.upcoming().count() + 1),
            Some(TRACKS_PER_ALBUM)
        );
    }

    fn expected_queue(start: usize) -> Option<PlaybackQueue> {
        let album = AlbumId::try_from(FIRST_ALBUM).ok()?;
        let tracks = FakeLibrary::tracks(&album).ok()?;
        PlaybackQueue::new(tracks, start).ok()
    }

    #[gpui::test]
    fn opens_an_album_with_its_tracks_from_the_grid(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        let tracks = opened
            .album_page(cx)
            .map(|page| cx.read(|cx| page.read(cx).track_count()));

        assert_eq!(tracks, Some(TRACKS_PER_ALBUM));
    }

    #[gpui::test]
    fn activating_the_third_track_queues_the_whole_album_from_it(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, track_id(THIRD_TRACK)).is_some());

        let expected = expected_queue(THIRD_TRACK);
        assert!(expected.is_some(), "the expected queue is valid");
        assert_eq!(
            opened.connector.player.commands(),
            expected.map(Command::Play).into_iter().collect::<Vec<_>>()
        );
    }

    #[gpui::test]
    fn the_play_button_starts_the_album_from_its_first_track(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, PLAY_ID).is_some());

        assert_eq!(
            opened.connector.player.commands(),
            expected_queue(0)
                .map(Command::Play)
                .into_iter()
                .collect::<Vec<_>>()
        );
    }
}
