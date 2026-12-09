use gpui_kit::{
    ClickEvent, Context, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, StatefulInteractiveElement, Styled, TestSupportExt, Window, div,
    px, svg,
};

use super::{AlbumPage, AlbumState};
use crate::app_shell::action_menu::{ActionMenu, MenuTarget};
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const ALBUM_MORE_ID: &str = "album-more";
pub(in crate::app_shell) const TRACK_MORE_ID: &str = "album-track-more";
pub(super) const MORE_SIZE: f32 = 28.0;
const MORE_ICON_SIZE: f32 = 16.0;
const MORE_RADIUS: f32 = 6.0;
const HEADER_MORE_SIZE: f32 = 32.0;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;

impl AlbumPage {
    #[must_use]
    pub(in crate::app_shell) fn with_menu(mut self, menu: Entity<ActionMenu>) -> Self {
        self.menu = Some(menu);
        self
    }

    fn open_menu(
        &self,
        target: MenuTarget,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(menu) = &self.menu {
            menu.update(cx, |menu, cx| menu.open(target, position, window, cx));
        }
    }

    fn track_target(&self, index: usize) -> Option<MenuTarget> {
        let AlbumState::Ready(album) = &self.state else {
            return None;
        };
        album.tracks.get(index).map(|track| MenuTarget::Track {
            track: Box::new(track.clone()),
            entry: None,
        })
    }

    fn album_target(&self) -> Option<MenuTarget> {
        let AlbumState::Ready(album) = &self.state else {
            return None;
        };
        Some(MenuTarget::Album(Box::new(album.album.clone())))
    }

    pub(super) fn with_track_menu<E: InteractiveElement + ParentElement + IntoElement>(
        &self,
        element: E,
        index: usize,
        row_group: &'static str,
        cx: &Context<Self>,
    ) -> E {
        if self.menu.is_none() {
            return element;
        }
        element
            .child(
                div()
                    .id(TRACK_MORE_ID)
                    .test_support()
                    .size(px(MORE_SIZE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(MORE_RADIUS))
                    .opacity(HIDDEN)
                    .group_hover(row_group, |style| style.opacity(SHOWN))
                    .hover(|style| style.bg(palette(cx).hover_background))
                    .on_click(cx.listener(move |page, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if let Some(target) = page.track_target(index) {
                            page.open_menu(target, event.position(), window, cx);
                        }
                    }))
                    .child(
                        svg()
                            .path(IconName::More.path())
                            .size(px(MORE_ICON_SIZE))
                            .text_color(palette(cx).muted_text),
                    ),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |page, event: &MouseDownEvent, window, cx| {
                    if let Some(target) = page.track_target(index) {
                        page.open_menu(target, event.position, window, cx);
                    }
                }),
            )
    }

    pub(super) fn render_more_button(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        self.menu.as_ref()?;
        Some(
            div()
                .id(ALBUM_MORE_ID)
                .test_support()
                .size(px(HEADER_MORE_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(MORE_RADIUS))
                .border_1()
                .border_color(palette(cx).border)
                .cursor_pointer()
                .hover(|style| style.bg(palette(cx).hover_background))
                .on_click(cx.listener(|page, event: &ClickEvent, window, cx| {
                    if let Some(target) = page.album_target() {
                        page.open_menu(target, event.position(), window, cx);
                    }
                }))
                .child(
                    svg()
                        .path(IconName::More.path())
                        .size(px(MORE_ICON_SIZE))
                        .text_color(palette(cx).text),
                ),
        )
    }
}
