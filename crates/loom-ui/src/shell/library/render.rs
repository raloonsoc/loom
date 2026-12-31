use loom_domain::Server;
use rune::{Anim, Cx, El, Transition, col, el, text};

use super::super::ambience::Themes;
use super::super::chrome::{BEHIND_PLAYER, below_title_bar, beside_sidebar};
use super::super::immersive::Immersion;
use super::super::player_bar;
use super::super::screen::{Page, Screen};
use super::super::sidebar::{self, LibraryView};
use super::super::title_bar::{TITLE_BAR_HEIGHT, window_frame::WindowFrame};
use super::{AlbumSlot, Browser, LibraryContent, PAGE_LAYER_ID, PageId, ShownPage};
use crate::ActiveTheme;
use crate::Shell;
use crate::page_transition;
use crate::shell::albums::{self, Listing};
use crate::theme::{TRANSPARENT, gpui_text_style};

pub(in crate::shell) const PAGE_AREA_KEY: &str = "page-area";
const PAGE_AREA_BORDER: f32 = 1.0;
const CHROME_ORDER: i16 = 1;
const EMPTY_PAGE_KEY: &str = "page-empty";
const CONNECTING_PAGE_KEY: &str = "page-connecting";
const FAILED_PAGE_KEY: &str = "page-failed";
const PLACEHOLDER_KEY: &str = "page-placeholder";
const CONNECTING_LABEL: &str = "Connecting to";
const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const BODY_SIZE: f32 = 14.0;
const BODY_WEIGHT: f32 = 400.0;
const TRANSITION_PREFIX: &str = "page-";

pub(crate) fn render(
    shell: &Shell,
    cx: &Cx<Shell>,
    plain: &ActiveTheme,
    themes: &Themes,
    scale: f32,
    immersion: Immersion,
    frame: WindowFrame,
) -> El {
    let Screen::Library {
        server,
        page,
        content,
    } = &shell.screen
    else {
        return el();
    };
    let theme = &themes.window;
    let palette = &theme.palette;
    let shown = (!immersion.covers_page())
        .then(|| page_body(shell, cx, *page, server, content, &themes.page, scale));
    let mode = shell.settings.sidebar;
    let bar = shell
        .browser()
        .filter(|browser| browser.sheet() != player_bar::Sheet::Open)
        .and_then(|browser| player_bar::render(browser, cx, shell.page_width(cx), theme, scale));
    let hidden_edge = if bar.is_some() { BEHIND_PLAYER } else { 0.0 };
    let main = col()
        .key(PAGE_LAYER_ID)
        .w_full()
        .h_full()
        .pb(hidden_edge)
        .fill(themes.page.palette.page_surface.into())
        .opacity(1.0 - immersion.level())
        .opacity_motion(Anim::INSTANT)
        .transition(Transition::none())
        .children(shown.map(|(key, body)| {
            let body = if fills_window(shell, *page) {
                body
            } else {
                below_title_bar(mode, body)
            };
            page_transition(key, body)
        }));
    let sheet = shell
        .browser()
        .filter(|browser| browser.sheet() != player_bar::Sheet::Closed)
        .and_then(|browser| player_bar::render_sheet(shell, browser, cx, plain, scale, immersion));
    let line = if palette.chrome_line == TRANSPARENT {
        0.0
    } else {
        PAGE_AREA_BORDER
    };
    let page_area = col()
        .key(PAGE_AREA_KEY)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .border_layout()
        .border_sides(
            [line, 0.0, 0.0, 0.0],
            immersion.chrome(palette.chrome_line).into(),
        )
        .clip_corners([0.0; 4])
        .children(bar)
        .children(sheet);
    el().w_full()
        .h_full()
        .child(sidebar::render(shell, cx, theme, scale, immersion, frame).paint_order(CHROME_ORDER))
        .child(main)
        .child(beside_sidebar(mode, page_area).pin(
            Some(0.0),
            Some(TITLE_BAR_HEIGHT),
            Some(0.0),
            Some(0.0),
        ))
}

fn fills_window(shell: &Shell, page: Page) -> bool {
    let Page::Library(view) = page else {
        return false;
    };
    shell
        .browser()
        .and_then(|browser| browser.shown(view))
        .is_some_and(|shown| matches!(shown, ShownPage::Album(_) | ShownPage::Artist(_)))
}

fn transition_key(page: PageId) -> String {
    format!("{TRANSITION_PREFIX}{}", page.value())
}

fn page_body(
    shell: &Shell,
    cx: &Cx<Shell>,
    page: Page,
    server: &Server,
    content: &LibraryContent,
    theme: &ActiveTheme,
    scale: f32,
) -> (String, El) {
    match page {
        Page::Settings(section) => (
            format!("{TRANSITION_PREFIX}{}", section.entry_id()),
            super::super::settings::render(
                shell,
                section,
                server,
                content,
                shell.page_width(cx),
                theme,
                scale,
            ),
        ),
        Page::Library(view) => library_body(shell, cx, view, server, content, theme, scale),
    }
}

fn library_body(
    shell: &Shell,
    cx: &Cx<Shell>,
    view: LibraryView,
    server: &Server,
    content: &LibraryContent,
    theme: &ActiveTheme,
    scale: f32,
) -> (String, El) {
    match content {
        LibraryContent::Connecting => (
            CONNECTING_PAGE_KEY.to_owned(),
            placeholder(
                view.label(),
                format!("{CONNECTING_LABEL} {}…", server.url.as_str()),
                false,
                theme,
                scale,
            ),
        ),
        LibraryContent::Failed(error) => (
            FAILED_PAGE_KEY.to_owned(),
            placeholder(view.label(), error.to_string(), true, theme, scale),
        ),
        LibraryContent::Ready(browser) => ready_body(shell, cx, view, browser, theme, scale),
    }
}

fn ready_body(
    shell: &Shell,
    cx: &Cx<Shell>,
    view: LibraryView,
    browser: &Browser,
    theme: &ActiveTheme,
    scale: f32,
) -> (String, El) {
    let Some(shown) = browser.shown(view) else {
        return (EMPTY_PAGE_KEY.to_owned(), el());
    };
    let key = transition_key(shown.id());
    let body = match shown {
        ShownPage::Album(id) => browser
            .album
            .as_ref()
            .filter(|page| page.id == id)
            .map_or_else(el, |page| {
                super::super::album_page::render(
                    browser,
                    page,
                    cx,
                    theme,
                    scale,
                    shell.settings.sidebar,
                )
            }),
        ShownPage::Artist(id) => browser
            .artist
            .as_ref()
            .filter(|page| page.id == id)
            .map_or_else(el, |page| {
                crate::shell::artist_page::render(shell, cx, theme, page)
            }),
        ShownPage::Filtered(id) => browser
            .filtered
            .as_ref()
            .filter(|page| page.id == id)
            .map_or_else(el, |page| {
                albums::render(
                    shell,
                    cx,
                    theme,
                    Listing {
                        slot: AlbumSlot::Filtered,
                        page: id,
                        scroll: &page.scroll,
                        title: &page.title,
                        layout: page.layout,
                        list: &page.albums,
                    },
                )
            }),
        ShownPage::Playlist(id) => browser
            .playlist
            .as_ref()
            .filter(|page| page.id == id)
            .map_or_else(el, |page| {
                super::super::playlist_page::render(shell, cx, page, theme, scale)
            }),
        ShownPage::View(view, id) => browser.view_page(view).map_or_else(el, |page| {
            if let Some(list) = &page.albums {
                albums::render(
                    shell,
                    cx,
                    theme,
                    Listing {
                        slot: AlbumSlot::View(view),
                        page: id,
                        scroll: &page.scroll,
                        title: view.label(),
                        layout: shell.settings.album_layout,
                        list,
                    },
                )
            } else if matches!(view, LibraryView::Years | LibraryView::Genres) {
                super::browse::render(browser, view, &page.scroll, shell.page_width(cx), cx, theme)
            } else if view == LibraryView::Home {
                super::pages::home_page(browser, page, shell.page_width(cx), theme, cx)
            } else if view == LibraryView::Artists {
                crate::shell::artist_grid::render(browser, view, shell.page_width(cx), cx, theme)
            } else {
                match view {
                    LibraryView::Radio => {
                        super::pages::radio_page(shell, &page.scroll, theme, scale)
                    }
                    LibraryView::Podcasts => {
                        super::pages::podcasts_page(shell, &page.scroll, theme, scale)
                    }
                    LibraryView::Favorites => {
                        super::pages::favorites_page(shell, cx, &page.scroll, theme, scale)
                    }
                    LibraryView::Folders => {
                        super::pages::folders_page(shell, cx, &page.scroll, theme, scale)
                    }
                    _ => super::pages::title_page(view.label(), &page.scroll, theme, scale),
                }
            }
        }),
    };
    (key, body)
}

fn placeholder(
    title: &'static str,
    message: String,
    failed: bool,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let message_color = if failed {
        palette.danger_text
    } else {
        palette.muted_text
    };
    col()
        .key(PLACEHOLDER_KEY)
        .w_full()
        .h_full()
        .padding(PAGE_PADDING)
        .gap(SECTION_GAP)
        .child(
            text(title)
                .w_full()
                .wrap()
                .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                .color(palette.text.into()),
        )
        .child(
            text(message)
                .w_full()
                .wrap()
                .font(gpui_text_style(BODY_SIZE, BODY_WEIGHT, scale))
                .color(message_color.into()),
        )
}
