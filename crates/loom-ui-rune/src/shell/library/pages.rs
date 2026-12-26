use std::borrow::Cow;

use loom_domain::Album;
use rune::{Color, Cursor, Cx, El, GrowthSpec, ScrollSpec, Spring, TextStyle, col, el, row, text};

use super::{AlbumSlot, PageId};
use crate::ActiveTheme;
use crate::shell::Shell;
use crate::shell::page_scroll::PageScroll;
use crate::shell::podcast_view;
use crate::shell::radio_view;
use crate::theme::gpui_text_style;

const PAGE_PADDING: f32 = 40.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SETTINGS_TITLE_SIZE: f32 = 28.0;
const SETTINGS_TITLE_WEIGHT: f32 = 700.0;
const ALBUM_LIST_GAP: f32 = 16.0;
pub(crate) const ALBUM_ROW_HEIGHT: f32 = 36.0;
const ALBUM_ROW_PADDING_X: f32 = 8.0;
const ALBUM_ROW_TEXT_SIZE: f32 = 14.0;
const ALBUM_ROW_TEXT_WEIGHT: f32 = 400.0;
const ALBUM_ROWS_KEY: &str = "album-rows";
const ALBUM_ROW_FALLBACK: &str = "album-row-";
const ALBUM_LIST_CONTENT_KEY: &str = "album-list-content";
const TITLE_CONTENT_KEY: &str = "title-content";
const SETTINGS_CONTENT_KEY: &str = "settings-content";

fn album_at(shell: &Shell, slot: AlbumSlot, page: PageId, index: usize) -> Option<&Album> {
    shell.browser()?.album_list(slot, page)?.albums.get(index)
}

fn album_count(shell: &Shell, slot: AlbumSlot, page: PageId) -> usize {
    shell
        .browser()
        .and_then(|browser| browser.album_list(slot, page))
        .map_or(0, |list| list.albums.len())
}

pub(super) fn album_list_page(
    shell: &Shell,
    slot: AlbumSlot,
    page: PageId,
    scroll: &PageScroll,
    title: Option<&str>,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let text_color: Color = palette.text.into();
    let text_style = gpui_text_style(ALBUM_ROW_TEXT_SIZE, ALBUM_ROW_TEXT_WEIGHT, scale);
    let list_style = gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale);
    let count = album_count(shell, slot, page);
    let rows = col()
        .key(ALBUM_ROWS_KEY)
        .w_full()
        .growth(GrowthSpec::default())
        .no_scroll_anchor()
        .virtual_rows(
            count,
            ALBUM_ROW_HEIGHT,
            move |state: &Shell, index| {
                album_at(state, slot, page, index).map_or_else(
                    || Cow::Owned(format!("{ALBUM_ROW_FALLBACK}{index}")),
                    |album| Cow::Borrowed(album.id.as_ref()),
                )
            },
            move |state: &Shell, index| {
                let Some(album) = album_at(state, slot, page, index) else {
                    return el();
                };
                let id = album.id.clone();
                let name = album.name.clone();
                album_row(name, text_style, move |shell| shell.open_album(id.clone()))
            },
        );
    let mut content = col()
        .key(ALBUM_LIST_CONTENT_KEY)
        .w_full()
        .padding(PAGE_PADDING)
        .gap(ALBUM_LIST_GAP);
    if let Some(title) = title {
        content = content.child(
            text(title.to_owned())
                .w_full()
                .wrap()
                .font(list_style)
                .color(text_color),
        );
    }
    let viewport = col()
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .mount_whole()
        .fill(palette.surface.into())
        .child(content.child(rows));
    scroll.attach(viewport)
}

fn album_row(name: String, style: TextStyle, on_press: impl Fn(&mut Shell) + 'static) -> El {
    row()
        .w_full()
        .h(ALBUM_ROW_HEIGHT)
        .px(ALBUM_ROW_PADDING_X)
        .items_center()
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell| on_press(shell))
        .child(text(name).font(style))
}

pub(super) fn radio_page(
    shell: &Shell,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    radio_view::render(shell, scroll, theme, scale)
}

pub(super) fn podcasts_page(
    shell: &Shell,
    cx: &Cx<Shell>,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    podcast_view::render(shell, scroll, cx, theme, scale)
}

pub(super) fn title_page(title: &str, scroll: &PageScroll, theme: &ActiveTheme, scale: f32) -> El {
    titled_page(
        TITLE_CONTENT_KEY,
        title,
        TITLE_SIZE,
        TITLE_WEIGHT,
        scroll,
        theme,
        scale,
    )
}

pub(super) fn settings_page(
    title: &str,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    titled_page(
        SETTINGS_CONTENT_KEY,
        title,
        SETTINGS_TITLE_SIZE,
        SETTINGS_TITLE_WEIGHT,
        scroll,
        theme,
        scale,
    )
}

fn titled_page(
    content_key: &'static str,
    title: &str,
    size: f32,
    weight: f32,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let content = col().key(content_key).w_full().padding(PAGE_PADDING).child(
        text(title.to_owned())
            .w_full()
            .wrap()
            .font(gpui_text_style(size, weight, scale))
            .color(palette.text.into()),
    );
    let viewport = col()
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .mount_whole()
        .fill(palette.surface.into())
        .child(content);
    scroll.attach(viewport)
}
