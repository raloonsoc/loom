use gpui_kit::component::input::Input;
use gpui_kit::{
    AnyElement, App, Context, ElementId, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, deferred, div, px,
    svg,
};
use loom_domain::{Album, Artist, CoverArtId, Track};

use super::{CommandPalette, Results};
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::cover_cache::CoverCache;
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::keymap::{COMMAND_PALETTE_CONTEXT, CloseCommandPalette};
use crate::theme::palette;

pub(in crate::app_shell) const PALETTE_ID: &str = "command-palette";
pub(in crate::app_shell) const INPUT_ID: &str = "command-palette-input";
pub(in crate::app_shell) const SONG_ROW_PREFIX: &str = "palette-song";
pub(in crate::app_shell) const ALBUM_ROW_PREFIX: &str = "palette-album";
pub(in crate::app_shell) const ARTIST_ROW_PREFIX: &str = "palette-artist";
const RESULTS_ID: &str = "command-palette-results";
const INPUT_LABEL: &str = "Search music";

const HINT: &str = "Find songs, albums, and artists on your server.";
const SEARCHING_LABEL: &str = "Searching…";
const FAILED_LABEL: &str = "Couldn't search the server.";
const NO_RESULTS_PREFIX: &str = "No results for";
const SONGS_HEADING: &str = "Songs";
const ALBUMS_HEADING: &str = "Albums";
const ARTISTS_HEADING: &str = "Artists";
const SONG_KIND: &str = "Song";
const ALBUM_KIND: &str = "Album";
const ARTIST_KIND: &str = "Artist";
const KIND_SEPARATOR: &str = " · ";

const PALETTE_PRIORITY: usize = 2;
const PALETTE_WIDTH: f32 = 640.0;
const PALETTE_TOP: f32 = 96.0;
const PALETTE_RADIUS: f32 = 16.0;
const PALETTE_PADDING: f32 = 8.0;
const RESULTS_MAX_HEIGHT: f32 = 440.0;
const SEARCH_ICON_SIZE: f32 = 16.0;
const STATUS_PADDING: f32 = 16.0;
const STATUS_SIZE: f32 = 13.0;
const HEADING_SIZE: f32 = 11.0;
const HEADING_PADDING_X: f32 = 10.0;
const HEADING_PADDING_TOP: f32 = 10.0;
const HEADING_PADDING_BOTTOM: f32 = 4.0;
const ROW_HEIGHT: f32 = 48.0;
const ROW_PADDING_X: f32 = 10.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_GAP: f32 = 12.0;
const ROW_COVER_SIZE: f32 = 36.0;
const TITLE_SIZE: f32 = 14.0;
const SUBTITLE_SIZE: f32 = 12.0;

struct Row {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    cover: Option<CoverArtId>,
    placeholder: IconName,
    shape: TileShape,
}

fn subtitle(kind: &'static str, credit: Option<&str>) -> SharedString {
    match credit {
        Some(credit) if !credit.is_empty() => format!("{kind}{KIND_SEPARATOR}{credit}").into(),
        Some(_) | None => SharedString::new_static(kind),
    }
}

fn song_row(position: usize, track: &Track) -> Row {
    Row {
        id: (SONG_ROW_PREFIX, position).into(),
        title: track.title.clone().into(),
        subtitle: subtitle(SONG_KIND, track.artists.display.as_deref()),
        cover: track.cover_art.clone(),
        placeholder: IconName::MusicNote,
        shape: TileShape::Square,
    }
}

fn album_row(position: usize, album: &Album) -> Row {
    Row {
        id: (ALBUM_ROW_PREFIX, position).into(),
        title: album.name.clone().into(),
        subtitle: subtitle(ALBUM_KIND, album.artists.display.as_deref()),
        cover: album.cover_art.clone(),
        placeholder: IconName::Album,
        shape: TileShape::Square,
    }
}

fn artist_row(position: usize, artist: &Artist) -> Row {
    Row {
        id: (ARTIST_ROW_PREFIX, position).into(),
        title: artist.name.clone().into(),
        subtitle: subtitle(ARTIST_KIND, None),
        cover: artist.cover_art.clone(),
        placeholder: IconName::Artist,
        shape: TileShape::Round,
    }
}

fn render_status(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .p(px(STATUS_PADDING))
        .text_size(px(STATUS_SIZE))
        .text_color(palette(cx).muted_text)
        .child(message.into())
        .into_any_element()
}

fn render_heading(heading: &'static str, cx: &App) -> AnyElement {
    div()
        .px(px(HEADING_PADDING_X))
        .pt(px(HEADING_PADDING_TOP))
        .pb(px(HEADING_PADDING_BOTTOM))
        .text_size(px(HEADING_SIZE))
        .text_color(palette(cx).muted_text)
        .child(heading.to_uppercase())
        .into_any_element()
}

impl CommandPalette {
    fn render_row(
        &self,
        row: Row,
        on_click: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = row.cover.as_ref().and_then(|id| {
            self.services
                .covers
                .update(cx, |covers: &mut CoverCache, cx| covers.cover(id, cx))
        });
        div()
            .id(row.id)
            .test_support()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|row| row.bg(palette(cx).hover_background))
            .on_click(cx.listener(move |palette, _, window, cx| on_click(palette, window, cx)))
            .child(render_cover(
                cover,
                row.placeholder,
                px(ROW_COVER_SIZE),
                row.shape,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(div().text_size(px(TITLE_SIZE)).truncate().child(row.title))
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .truncate()
                            .child(row.subtitle),
                    ),
            )
            .into_any_element()
    }

    fn render_results(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (query, items) = match &self.results {
            Results::Idle => return vec![render_status(HINT, cx)],
            Results::Searching => return vec![render_status(SEARCHING_LABEL, cx)],
            Results::Failed => return vec![render_status(FAILED_LABEL, cx)],
            Results::Ready { query, items } => (query, items),
        };
        if items.tracks.is_empty() && items.albums.is_empty() && items.artists.is_empty() {
            return vec![render_status(format!("{NO_RESULTS_PREFIX} “{query}”."), cx)];
        }
        let mut elements = Vec::new();
        if !items.tracks.is_empty() {
            elements.push(render_heading(SONGS_HEADING, cx));
            for (position, track) in items.tracks.iter().enumerate() {
                let row = song_row(position, track);
                elements.push(self.render_row(
                    row,
                    move |palette, window, cx| palette.play_song(position, window, cx),
                    cx,
                ));
            }
        }
        if !items.albums.is_empty() {
            elements.push(render_heading(ALBUMS_HEADING, cx));
            for (position, album) in items.albums.iter().enumerate() {
                let id = album.id.clone();
                elements.push(self.render_row(
                    album_row(position, album),
                    move |palette, window, cx| palette.open_album(id.clone(), window, cx),
                    cx,
                ));
            }
        }
        if !items.artists.is_empty() {
            elements.push(render_heading(ARTISTS_HEADING, cx));
            for (position, artist) in items.artists.iter().enumerate() {
                let id = artist.id.clone();
                elements.push(self.render_row(
                    artist_row(position, artist),
                    move |palette, window, cx| palette.open_artist(id.clone(), window, cx),
                    cx,
                ));
            }
        }
        elements
    }
}

impl Render for CommandPalette {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let panel = glass_surface(
            div()
                .id(PALETTE_ID)
                .test_support()
                .key_context(COMMAND_PALETTE_CONTEXT)
                .occlude()
                .w(px(PALETTE_WIDTH))
                .p(px(PALETTE_PADDING))
                .flex()
                .flex_col()
                .text_color(palette(cx).text)
                .on_mouse_down_out(cx.listener(|palette, _, window, cx| palette.close(window, cx)))
                .on_action(cx.listener(|palette, _: &CloseCommandPalette, window, cx| {
                    palette.close(window, cx);
                })),
            PALETTE_RADIUS,
            cx,
        )
        .child(
            Input::new(&self.input)
                .id(INPUT_ID)
                .aria_label(INPUT_LABEL)
                .appearance(false)
                .prefix(
                    svg()
                        .path(IconName::Search.path())
                        .size(px(SEARCH_ICON_SIZE))
                        .text_color(palette(cx).muted_text),
                ),
        )
        .child(
            div()
                .id(RESULTS_ID)
                .max_h(px(RESULTS_MAX_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .children(self.render_results(cx)),
        );
        deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .justify_center()
                .pt(px(PALETTE_TOP))
                .child(panel),
        )
        .with_priority(PALETTE_PRIORITY)
        .into_any_element()
    }
}
