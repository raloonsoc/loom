use rune::{Cx, El, ScrollSpec, col, text};

use super::super::page_scroll::PageScroll;
use super::{Browser, ViewPage, home};
use crate::ActiveTheme;
use crate::shell::Shell;
use crate::shell::favorites;
use crate::shell::folder_view;
use crate::shell::podcast_view;
use crate::shell::radio_view;
use crate::theme::gpui_text_style;

const PAGE_PADDING: f32 = 40.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SETTINGS_TITLE_SIZE: f32 = 28.0;
const SETTINGS_TITLE_WEIGHT: f32 = 700.0;
const TITLE_CONTENT_KEY: &str = "title-content";
const SETTINGS_CONTENT_KEY: &str = "settings-content";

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

pub(super) fn favorites_page(
    shell: &Shell,
    cx: &Cx<Shell>,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    favorites::render(shell, cx, scroll, theme, scale)
}

pub(super) fn folders_page(
    shell: &Shell,
    cx: &Cx<Shell>,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    folder_view::render(shell, cx, scroll, theme, scale)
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

pub(super) fn home_page(
    browser: &Browser,
    page: &ViewPage,
    theme: &ActiveTheme,
    scale: f32,
    cx: &Cx<Shell>,
) -> El {
    home::home_page(browser, page, theme, scale, cx)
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
