use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, EventEmitter, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, div,
};
use loom_domain::{ArtistCredits, CreditSegment, CreditedArtist};

use super::album_tile::OpenArtist;

pub(super) fn artist_link_id(link_id: &'static str, artist: usize) -> ElementId {
    (link_id, artist).into()
}

pub(super) fn render_artist_links<V: EventEmitter<OpenArtist>>(
    link_id: &'static str,
    credits: &ArtistCredits,
    cx: &Context<V>,
) -> Div {
    let mut artist = 0;
    let mut links: Vec<AnyElement> = Vec::new();
    for segment in credits.segments() {
        match segment {
            CreditSegment::Text(text) => links.push(
                div()
                    .flex_none()
                    .child(SharedString::from(text.to_owned()))
                    .into_any_element(),
            ),
            CreditSegment::Artist {
                artist: credited,
                text,
            } => {
                links.push(render_link(
                    artist_link_id(link_id, artist),
                    credited,
                    text,
                    cx,
                ));
                artist += 1;
            }
        }
    }
    div()
        .min_w_0()
        .flex()
        .overflow_hidden()
        .whitespace_nowrap()
        .children(links)
}

fn render_link<V: EventEmitter<OpenArtist>>(
    id: ElementId,
    artist: &CreditedArtist,
    text: &str,
    cx: &Context<V>,
) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .min_w_0()
        .truncate()
        .when_some(artist.id.clone(), |link, id| {
            link.cursor_pointer()
                .hover(Styled::underline)
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.emit(OpenArtist(id.clone()));
                }))
        })
        .child(SharedString::from(text.to_owned()))
        .into_any_element()
}
