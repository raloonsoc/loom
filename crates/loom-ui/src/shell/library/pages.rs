use rune::{Cx, El, ScrollSpec, col, text};

use super::super::chrome::PAGE_BOTTOM;
use super::super::page_scroll::PageScroll;
use super::{Browser, ViewPage, home};
use crate::ActiveTheme;
use crate::shell::Shell;
use crate::shell::favorites;
use crate::shell::folder_view;
use crate::shell::podcast_view;
use crate::shell::radio_view;
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;

const PAGE_PADDING: f32 = 40.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const TITLE_CONTENT_KEY: &str = "title-content";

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
    page_width: f32,
    theme: &ActiveTheme,
    cx: &Cx<Shell>,
) -> El {
    home::home_page(browser, page, page_width, theme, cx)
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
    let content = col()
        .key(content_key)
        .w_full()
        .padding(PAGE_PADDING)
        .pb(PAGE_BOTTOM)
        .child(
            text(title.to_owned())
                .w_full()
                .wrap()
                .font(gpui_text_style(size, weight, scale))
                .color(palette.text.into()),
        );
    let viewport = fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .child(content),
    );
    scroll.attach(viewport)
}
