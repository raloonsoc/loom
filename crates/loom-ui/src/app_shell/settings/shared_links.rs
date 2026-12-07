use gpui_kit::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div, px, svg,
};
use loom_domain::Share;

use super::controls::card;
use super::library::note;
use crate::app_shell::shares::Shares;
use crate::assets::IconName;
use crate::theme::palette;

const TITLE: &str = "Shared links";
const SUBTITLE: &str =
    "Anyone with one of these links can listen without an account. Click one to copy it.";
const NOTHING_SHARED: &str = "Nothing shared yet. Use Share link on an album or a track.";
const LINK_ID_PREFIX: &str = "shared-link";
const VISIT_NOUNS: (&str, &str) = ("visit", "visits");
const DETAIL_SEPARATOR: &str = " · ";

const ROW_HEIGHT: f32 = 52.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_GAP: f32 = 12.0;
const NAME_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 12.0;
const ICON_SIZE: f32 = 16.0;

pub(in crate::app_shell) fn shared_link_id(index: usize) -> ElementId {
    (LINK_ID_PREFIX, index).into()
}

pub(super) fn shared_links_card(shares: &Entity<Shares>, cx: &App) -> Option<AnyElement> {
    let state = shares.read(cx);
    if !state.available() {
        return None;
    }
    let rows = if state.list.is_empty() {
        vec![note(NOTHING_SHARED, cx)]
    } else {
        state
            .list
            .iter()
            .enumerate()
            .map(|(index, share)| link_row(index, share, shares, cx))
            .collect()
    };
    Some(card(TITLE, SUBTITLE, rows, cx).into_any_element())
}

fn link_row(index: usize, share: &Share, shares: &Entity<Shares>, cx: &App) -> AnyElement {
    let theme = palette(cx);
    let shares = shares.clone();
    let name: SharedString = share
        .description
        .clone()
        .unwrap_or_else(|| share.url.clone())
        .into();
    div()
        .id(shared_link_id(index))
        .test_support()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .border_t_1()
        .border_color(theme.border)
        .cursor_pointer()
        .hover(move |style| style.bg(theme.hover_background))
        .on_click(move |_, _, cx| shares.update(cx, |shares, cx| shares.copy(index, cx)))
        .child(
            svg()
                .path(IconName::Share.path())
                .size(px(ICON_SIZE))
                .text_color(theme.muted_text),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().text_size(px(NAME_SIZE)).child(name))
                .child(
                    div()
                        .truncate()
                        .text_size(px(DETAIL_SIZE))
                        .text_color(theme.muted_text)
                        .child(detail(share)),
                ),
        )
        .into_any_element()
}

fn detail(share: &Share) -> String {
    let (singular, plural) = VISIT_NOUNS;
    let visits = match share.visits {
        1 => format!("1 {singular}"),
        count => format!("{count} {plural}"),
    };
    [share.url.as_str(), visits.as_str()].join(DETAIL_SEPARATOR)
}
