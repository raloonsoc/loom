use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use loom_domain::Server;

use super::SettingsSection;
use crate::app_shell::AppShell;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::sidebar::SidebarEntry;
use crate::theme::palette;

const NAV_LABEL: &str = "SETTINGS";
const PAGE_ID: &str = "settings-page";
const NAV_WIDTH: f32 = 200.0;
const NAV_PADDING: f32 = 12.0;
const NAV_GAP: f32 = 2.0;
const NAV_LABEL_SIZE: f32 = 11.0;
const NAV_LABEL_PADDING_X: f32 = 8.0;
const NAV_LABEL_GAP: f32 = 10.0;
const PAGE_PADDING_X: f32 = 40.0;
const PAGE_PADDING_TOP: f32 = 32.0;
const PAGE_PADDING_BOTTOM: f32 = 112.0;
const PAGE_GAP: f32 = 24.0;
const PAGE_MAX_WIDTH: f32 = 880.0;
const HEADER_GAP: f32 = 4.0;
const TITLE_SIZE: f32 = 28.0;
const SUBTITLE_SIZE: f32 = 14.0;

impl AppShell {
    pub(in crate::app_shell) fn render_settings(
        &self,
        section: SettingsSection,
        server: &Server,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> AnyElement {
        let body = match section {
            SettingsSection::General => self.render_general(cx),
            SettingsSection::Library => Self::render_library_settings(content, cx),
            SettingsSection::Servers => Self::render_servers(server, content, cx),
            SettingsSection::Playback => self.render_playback(cx),
            SettingsSection::Shortcuts => Self::render_shortcuts(cx),
            SettingsSection::Appearance => self.render_appearance(cx),
        };
        let action = match section {
            SettingsSection::Servers => Some(Self::render_sign_out(cx)),
            SettingsSection::General
            | SettingsSection::Library
            | SettingsSection::Playback
            | SettingsSection::Shortcuts
            | SettingsSection::Appearance => None,
        };

        div()
            .size_full()
            .flex()
            .bg(palette(cx).surface)
            .child(Self::render_settings_nav(section, cx))
            .child(
                div()
                    .id(PAGE_ID)
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.controls.scroll)
                    .px(px(PAGE_PADDING_X))
                    .pt(px(PAGE_PADDING_TOP))
                    .pb(px(PAGE_PADDING_BOTTOM))
                    .child(
                        div()
                            .max_w(px(PAGE_MAX_WIDTH))
                            .flex()
                            .flex_col()
                            .gap(px(PAGE_GAP))
                            .child(Self::render_settings_header(section, action, cx))
                            .child(body),
                    ),
            )
            .into_any_element()
    }

    fn render_settings_header(
        section: SettingsSection,
        action: Option<AnyElement>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .items_end()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(HEADER_GAP))
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(section.label()),
                    )
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(section.subtitle()),
                    ),
            )
            .children(action)
    }

    fn render_settings_nav(active: SettingsSection, cx: &Context<Self>) -> impl IntoElement {
        div()
            .w(px(NAV_WIDTH))
            .h_full()
            .flex_none()
            .p(px(NAV_PADDING))
            .flex()
            .flex_col()
            .gap(px(NAV_GAP))
            .border_r_1()
            .border_color(palette(cx).border)
            .child(
                div()
                    .px(px(NAV_LABEL_PADDING_X))
                    .pb(px(NAV_LABEL_GAP))
                    .text_size(px(NAV_LABEL_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(NAV_LABEL),
            )
            .children(SettingsSection::ALL.into_iter().map(|section| {
                Self::render_sidebar_entry(
                    SidebarEntry {
                        id: section.entry_id(),
                        icon: section.icon(),
                        label: section.label(),
                        selected: section == active,
                    },
                    move |shell, cx| shell.open_settings(section, cx),
                    cx,
                )
            }))
    }
}
