mod actions;
mod chips;
mod entries;
mod footer;
mod rows;
mod search;
mod view;

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, ScrollHandle, Subscription, Task,
    Window,
};
use loom_domain::{AlbumId, ArtistId, SearchQuery, TrackCount};

use entries::{Entry, Filter, Found, Line, lines};

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::instant_mix::InstantMix;
use super::library::LibraryContent;
use super::player_bar::PlayerBar;
use super::{AppShell, Screen};
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;

const PLACEHOLDER: &str = "Search songs, albums, and artists";

enum Results {
    Idle,
    Searching,
    Ready { query: SearchQuery, found: Found },
    Failed,
}

pub(super) struct PaletteServices {
    pub(super) library: Arc<dyn MusicLibrary>,
    pub(super) covers: Entity<CoverCache>,
    pub(super) player: Option<Entity<PlayerBar>>,
    pub(super) menu: Entity<ActionMenu>,
    pub(super) mix: Entity<InstantMix>,
    pub(super) lyrics: Arc<dyn LyricsIndex>,
}

pub(super) struct CommandPalette {
    services: PaletteServices,
    input: Entity<InputState>,
    open: bool,
    return_focus: Option<FocusHandle>,
    results: Results,
    filter: Filter,
    selected: usize,
    scroll: ScrollHandle,
    generation: u64,
    latency: Option<Duration>,
    track_count: Option<TrackCount>,
    track_count_requested: bool,
    pending: Option<Task<()>>,
    counting: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<OpenAlbum> for CommandPalette {}

impl EventEmitter<OpenArtist> for CommandPalette {}

impl CommandPalette {
    pub(super) fn new(
        services: PaletteServices,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(PLACEHOLDER));
        let subscriptions = [
            cx.subscribe_in(
                &input,
                window,
                |palette, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => palette.schedule_search(cx),
                    InputEvent::PressEnter { .. } => palette.activate_selected(window, cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                },
            ),
            cx.observe(&services.covers, |_, _, cx| cx.notify()),
        ];
        Self {
            services,
            input,
            open: false,
            return_focus: None,
            results: Results::Idle,
            filter: Filter::All,
            selected: 0,
            scroll: ScrollHandle::new(),
            generation: 0,
            latency: None,
            track_count: None,
            track_count_requested: false,
            pending: None,
            counting: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            self.return_focus = window.focused(cx);
            self.open = true;
        }
        self.load_track_count(cx);
        cx.defer_in(window, |palette, window, cx| {
            palette
                .input
                .update(cx, |input, cx| input.focus(window, cx));
        });
        cx.notify();
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        if let Some(focus) = self.return_focus.take() {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn current_query(&self, cx: &App) -> Option<SearchQuery> {
        SearchQuery::try_from(self.input.read(cx).value().as_ref()).ok()
    }

    fn set_filter(&mut self, filter: Filter, cx: &mut Context<Self>) {
        if self.filter != filter {
            self.filter = filter;
            self.clamp_selection();
            self.reveal_selection();
            cx.notify();
        }
    }

    fn entries(&self) -> Vec<Entry> {
        match &self.results {
            Results::Ready { found, .. } => entries::entries(found, self.filter),
            Results::Idle | Results::Searching | Results::Failed => Vec::new(),
        }
    }

    fn lines(&self) -> Vec<Line> {
        match &self.results {
            Results::Ready { found, .. } => lines(found, self.filter),
            Results::Idle | Results::Searching | Results::Failed => Vec::new(),
        }
    }

    fn clamp_selection(&mut self) {
        self.selected = self.selected.min(self.entries().len().saturating_sub(1));
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(last) = self.entries().len().checked_sub(1) else {
            return;
        };
        self.selected = self.selected.saturating_add_signed(step).min(last);
        self.reveal_selection();
        cx.notify();
    }

    fn reveal_selection(&self) {
        let child = self.lines().iter().position(
            |line| matches!(line, Line::Row { position, .. } if *position == self.selected),
        );
        if let Some(child) = child {
            self.scroll.scroll_to_item(child);
        }
    }

    fn selected_entry(&self) -> Option<Entry> {
        self.entries().get(self.selected).copied()
    }

    fn activate_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.selected_entry() {
            self.activate(entry, window, cx);
        }
    }

    fn play_song(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Results::Ready { found, .. } = &self.results else {
            return;
        };
        let tracks = found
            .ranked
            .tracks
            .iter()
            .map(|ranked| ranked.item.clone())
            .collect();
        self.close(window, cx);
        if let Some(player) = &self.services.player {
            player.update(cx, |player, _| player.play(tracks, index));
        }
    }

    fn activate(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        let Results::Ready { found, .. } = &self.results else {
            return;
        };
        let ranked = &found.ranked;
        match entry {
            Entry::Song(index) => self.play_song(index, window, cx),
            Entry::Album(index) => {
                if let Some(album) = ranked.albums.get(index) {
                    let id = album.item.id.clone();
                    self.open_album(id, window, cx);
                }
            }
            Entry::Artist(index) => {
                if let Some(artist) = ranked.artists.get(index) {
                    let id = artist.item.id.clone();
                    self.open_artist(id, window, cx);
                }
            }
            Entry::Lyrics(index) => {
                if let Some(found) = found.lyrics.get(index) {
                    let (track, start) = (found.track.clone(), found.first.unwrap_or_default());
                    self.close(window, cx);
                    if let Some(player) = &self.services.player {
                        player.update(cx, |player, _| player.play_at(vec![track], 0, start));
                    }
                }
            }
        }
    }

    fn found(&self) -> Option<&Found> {
        match &self.results {
            Results::Ready { found, .. } => Some(found),
            Results::Idle | Results::Searching | Results::Failed => None,
        }
    }

    fn open_album(&mut self, id: AlbumId, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        cx.emit(OpenAlbum(id));
    }

    fn open_artist(&mut self, id: ArtistId, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        cx.emit(OpenArtist(id));
    }

    #[cfg(test)]
    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    #[cfg(test)]
    pub(super) fn input_focus(&self, cx: &App) -> FocusHandle {
        use gpui_kit::Focusable;
        self.input.focus_handle(cx)
    }

    #[cfg(test)]
    pub(super) fn typed(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    #[cfg(test)]
    pub(super) fn shown_query(&self) -> Option<&SearchQuery> {
        match &self.results {
            Results::Ready { query, .. } => Some(query),
            Results::Idle | Results::Searching | Results::Failed => None,
        }
    }
}

impl AppShell {
    pub(super) fn command_palette(&self) -> Option<Entity<CommandPalette>> {
        match &self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.palette.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        }
    }

    pub(super) fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.collapse_now_playing(cx);
        self.close_action_menu(cx);
        if let Some(palette) = self.command_palette() {
            palette.update(cx, |palette, cx| palette.open(window, cx));
        }
    }
}

#[cfg(test)]
mod tests;
