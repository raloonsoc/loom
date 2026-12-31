use loom_domain::SidebarMode;
use rune::{BackdropBlur, Cx, El, ScrollSpec, Spring, col, el, row};

use super::Shell;
use super::immersive::Immersion;
use super::sidebar::rail;
use super::title_bar::TITLE_BAR_HEIGHT;
use crate::theme::{Beneath, TRANSPARENT, Veil, WHITE, blend, veil};
use crate::visual::{Pane, fade_edges, glass_pane};
use crate::{ActiveTheme, Appearance, Palette, Rgba};

pub(super) const EDGE_GAP: f32 = 8.0;
pub(super) const PANE_BORDER: f32 = 1.0;
pub(super) const PAGE_BOTTOM: f32 = 96.0;
pub(super) const BEHIND_PLAYER: f32 = EDGE_GAP + PANE_RADIUS;
pub(super) const PANE_RADIUS: f32 = 18.0;
const LIGHT_SHEEN: f32 = 0.32;
const HEADER_STRIP_KEY: &str = "page-header-strip";
const STRIP_BLUR_SIGMA: f32 = 24.0;
const STRIP_EDGE: f32 = 12.0;
const DOWNWARDS_DEGREES: f32 = 180.0;

pub(super) fn sidebar_pane(
    element: El,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    immersion: Immersion,
) -> El {
    let palette = &theme.palette;
    let level = immersion.level();
    let faint = veil(palette, Veil::Faint);
    let sheen = Rgba {
        a: match theme.appearance {
            Appearance::Light => LIGHT_SHEEN,
            Appearance::Dark => faint.a,
        },
        ..WHITE
    };
    let glass = pane(cx, theme, Beneath::ShadedPicture);
    glass_pane(
        element,
        Pane {
            fill: blend(glass.fill, sheen, level),
            sheen: glass.sheen.map(|strength| strength * (1.0 - level)),
            edge: blend(glass.edge, faint, level),
            blurred: !immersion.covers_page(),
            ..glass
        },
    )
}

pub(super) fn player_pane(element: El, cx: &Cx<Shell>, theme: &ActiveTheme) -> El {
    glass_pane(element, pane(cx, theme, Beneath::Anything))
}

fn pane(cx: &Cx<Shell>, theme: &ActiveTheme, beneath: Beneath) -> Pane {
    let glass = theme.chrome_glass(beneath);
    let glass = if cx.system_reduced_transparency() {
        glass.solid()
    } else {
        glass
    };
    Pane {
        radius: PANE_RADIUS,
        fill: glass.tint,
        sheen: glass.sheen,
        edge: theme.palette.glass_edge,
        blurred: glass.tint.a < 1.0,
    }
}

pub(super) const fn page_left(mode: SidebarMode) -> f32 {
    rail::width(mode) + 2.0 * EDGE_GAP
}

pub(super) fn beside_sidebar(mode: SidebarMode, content: El) -> El {
    row()
        .w_full()
        .child(
            el().shrink_by(0.0)
                .animated_width(page_left(mode), rail::slide()),
        )
        .child(content)
}

pub(super) fn below_title_bar(mode: SidebarMode, page: El) -> El {
    col().w_full().h_full().pt(TITLE_BAR_HEIGHT).child(
        beside_sidebar(mode, el().grow(1.0).min_w(0.0).h_full().child(page))
            .grow(1.0)
            .min_h(0.0),
    )
}

pub(super) fn under_the_chrome(
    palette: &Palette,
    mode: SidebarMode,
    picture: impl IntoIterator<Item = El>,
    header_top: f32,
    content: El,
) -> El {
    fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .child(
                col()
                    .w_full()
                    .children(picture)
                    .child(header_strip(palette, header_top))
                    .child(beside_sidebar(mode, content.grow(1.0).min_w(0.0))),
            ),
    )
}

fn header_strip(palette: &Palette, header_top: f32) -> El {
    let ground = palette.page_ground();
    let cover = el()
        .key(HEADER_STRIP_KEY)
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .motion(Spring::NONE)
        .fill(ground.into())
        .stuck_reveal(header_top);
    let cover = if ground.a < 1.0 {
        cover.backdrop_blur(BackdropBlur::new(STRIP_BLUR_SIGMA))
    } else {
        cover
    };
    let edge = el()
        .pin(Some(0.0), None, Some(0.0), Some(-STRIP_EDGE))
        .h(STRIP_EDGE)
        .motion(Spring::NONE)
        .linear_gradient(
            DOWNWARDS_DEGREES.to_radians(),
            [(0.0, ground.into()), (1.0, TRANSPARENT.into())],
        )
        .stuck_reveal(header_top);
    el().w_full()
        .h(TITLE_BAR_HEIGHT)
        .shrink_by(0.0)
        .sticky_top(0.0)
        .child(cover)
        .children((palette.contrast.theme().is_none()).then_some(edge))
}
