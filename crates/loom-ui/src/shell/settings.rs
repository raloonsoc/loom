mod actions;
mod appearance;
mod controls;
mod general;
mod history;
mod library;
mod playback;
mod servers;
mod shortcuts;
mod updates;

use loom_domain::{AccentColor, Server, Settings, SidebarMode};
use rune::{Cx, El, ScrollSpec, TextEdit, Tx, col, row, text};

use super::screen::LibraryContent;
use super::sidebar::{SidebarEntry, sidebar_entry};
use super::update_pill::short_version;
use super::{PageScroll, Shell};
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
use crate::{ActiveTheme, IconName};

const SCROLL_KEY_PREFIX: &str = "scroll-";

const NAV_LABEL: &str = "SETTINGS";
const NAV_WIDTH: f32 = 200.0;
const NAV_PADDING: f32 = 12.0;
const NAV_GAP: f32 = 2.0;
const NAV_LABEL_SIZE: f32 = 11.0;
const NAV_LABEL_PADDING_X: f32 = 8.0;
const NAV_LABEL_PADDING_BOTTOM: f32 = 10.0;
const NAV_APART_GAP: f32 = 16.0;
const NAV_VERSION_SIZE: f32 = 12.0;
const NAV_BORDER_SIDES: [f32; 4] = [0.0, controls::BORDER_WIDTH, 0.0, 0.0];
const PAGE_PADDING_X: f32 = 40.0;
const PAGE_PADDING_TOP: f32 = 32.0;
const PAGE_PADDING_BOTTOM: f32 = 112.0;
const PAGE_GAP: f32 = 24.0;
const PAGE_MAX_WIDTH: f32 = 880.0;
const HEADER_GAP: f32 = 4.0;
const TITLE_SIZE: f32 = 28.0;
const SUBTITLE_SIZE: f32 = 14.0;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettingsSection {
    #[default]
    General,
    Library,
    Servers,
    Playback,
    Shortcuts,
    Appearance,
    Updates,
}

impl SettingsSection {
    pub const ALL: [Self; 7] = [
        Self::General,
        Self::Library,
        Self::Servers,
        Self::Playback,
        Self::Shortcuts,
        Self::Appearance,
        Self::Updates,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Library => "Library",
            Self::Servers => "Servers",
            Self::Playback => "Playback",
            Self::Shortcuts => "Shortcuts",
            Self::Appearance => "Appearance",
            Self::Updates => "Updates",
        }
    }

    #[must_use]
    pub const fn subtitle(self) -> &'static str {
        match self {
            Self::General => "How Loom starts.",
            Self::Library => "What Loom shows from your server.",
            Self::Servers => "Subsonic and OpenSubsonic servers Loom streams from.",
            Self::Playback => "How Loom plays your music.",
            Self::Shortcuts => "Keyboard shortcuts available anywhere in Loom.",
            Self::Appearance => "Choose how Loom looks.",
            Self::Updates => "The version of Loom you run, and newer ones.",
        }
    }

    #[must_use]
    pub const fn icon(self) -> IconName {
        match self {
            Self::General => IconName::Settings,
            Self::Library => IconName::Folder,
            Self::Servers => IconName::Server,
            Self::Playback => IconName::MusicNote,
            Self::Shortcuts => IconName::Keyboard,
            Self::Appearance => IconName::PaintBoard,
            Self::Updates => IconName::Refresh,
        }
    }

    #[must_use]
    pub const fn entry_id(self) -> &'static str {
        match self {
            Self::General => "settings-general",
            Self::Library => "settings-library",
            Self::Servers => "settings-servers",
            Self::Playback => "settings-playback",
            Self::Shortcuts => "settings-shortcuts",
            Self::Appearance => "settings-appearance",
            Self::Updates => "settings-updates",
        }
    }
}

pub(super) struct SettingsUi {
    custom_accent: TextEdit,
    pub(in crate::shell) volume_draft: Option<f32>,
    preamp_draft: Option<f32>,
}

impl SettingsUi {
    pub(super) fn new(settings: Settings) -> Self {
        let custom_text = match settings.accent {
            AccentColor::Custom(color) => color.to_string(),
            AccentColor::Theme | AccentColor::Swatch(_) => String::new(),
        };
        Self {
            custom_accent: TextEdit::new(custom_text),
            volume_draft: None,
            preamp_draft: None,
        }
    }
}

pub(super) fn section_scroll(section: SettingsSection) -> PageScroll {
    PageScroll::new(format!("{SCROLL_KEY_PREFIX}{}", section.entry_id()))
}

pub(super) fn render(
    shell: &Shell,
    section: SettingsSection,
    server: &Server,
    content: &LibraryContent,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let header = header(section, theme, scale);
    let body = section_body(shell, section, server, content, cx, theme, scale);
    let content = col()
        .w_full()
        .max_w(PAGE_MAX_WIDTH)
        .gap(PAGE_GAP)
        .child(header)
        .child(body);
    let viewport = fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .grow(1.0)
            .min_w(0.0)
            .scroll(ScrollSpec::default())
            .mount_whole()
            .px(PAGE_PADDING_X)
            .pt(PAGE_PADDING_TOP)
            .pb(PAGE_PADDING_BOTTOM)
            .fill(palette.page_surface.into())
            .child(content),
    );
    row()
        .w_full()
        .h_full()
        .fill(palette.page_surface.into())
        .child(settings_nav(section, theme, scale))
        .child(shell.settings_scroll.attach(viewport))
}

fn settings_nav(active: SettingsSection, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    col()
        .w(NAV_WIDTH)
        .h_full()
        .shrink_by(0.0)
        .padding(NAV_PADDING)
        .gap(NAV_GAP)
        .border_layout()
        .border_sides(NAV_BORDER_SIDES, palette.border.into())
        .child(
            col()
                .w_full()
                .px(NAV_LABEL_PADDING_X)
                .pb(NAV_LABEL_PADDING_BOTTOM)
                .child(
                    text(NAV_LABEL)
                        .w_full()
                        .font(gpui_text_style(NAV_LABEL_SIZE, controls::NORMAL, scale))
                        .color(palette.muted_text.into()),
                ),
        )
        .children(SettingsSection::ALL.map(|section| {
            let entry = sidebar_entry(
                SidebarEntry {
                    id: section.entry_id(),
                    icon: section.icon(),
                    label: section.label(),
                    selected: section == active,
                    mode: SidebarMode::Expanded,
                },
                move |shell: &mut Shell, tx: &mut Tx| shell.open_settings(section, tx),
                theme,
                scale,
            );
            match section {
                SettingsSection::Updates => with_installed_version(entry, theme, scale),
                SettingsSection::General
                | SettingsSection::Library
                | SettingsSection::Servers
                | SettingsSection::Playback
                | SettingsSection::Shortcuts
                | SettingsSection::Appearance => entry,
            }
        }))
}

fn with_installed_version(entry: El, theme: &ActiveTheme, scale: f32) -> El {
    entry.mt(NAV_APART_GAP).child(
        text(short_version(env!("CARGO_PKG_VERSION")))
            .font(gpui_text_style(NAV_VERSION_SIZE, controls::NORMAL, scale))
            .color(theme.palette.muted_text.into()),
    )
}

fn header(section: SettingsSection, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let left = col()
        .gap(HEADER_GAP)
        .child(
            text(section.label())
                .w_full()
                .wrap()
                .font(gpui_text_style(TITLE_SIZE, controls::BOLD, scale))
                .color(palette.text.into()),
        )
        .child(
            text(section.subtitle())
                .w_full()
                .wrap()
                .font(gpui_text_style(SUBTITLE_SIZE, controls::NORMAL, scale))
                .color(palette.muted_text.into()),
        );
    let action = match section {
        SettingsSection::Servers => Some(servers::sign_out_button(theme, scale)),
        SettingsSection::General
        | SettingsSection::Library
        | SettingsSection::Playback
        | SettingsSection::Shortcuts
        | SettingsSection::Appearance
        | SettingsSection::Updates => None,
    };
    row()
        .w_full()
        .items_end()
        .justify_between()
        .child(left)
        .children(action)
}

fn section_body(
    shell: &Shell,
    section: SettingsSection,
    server: &Server,
    content: &LibraryContent,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    match section {
        SettingsSection::General => general::render(shell, theme, scale),
        SettingsSection::Library => library::render(shell, content, cx, theme, scale),
        SettingsSection::Servers => servers::render(server, content, theme, scale),
        SettingsSection::Playback => playback::render(shell, theme, scale),
        SettingsSection::Shortcuts => shortcuts::render(theme, scale),
        SettingsSection::Appearance => appearance::render(shell, theme, scale),
        SettingsSection::Updates => updates::render(shell, theme, scale),
    }
}
