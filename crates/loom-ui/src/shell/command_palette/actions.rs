use rune::{Cursor, El, Spring, row, text};

use super::CommandPalette;
use super::entries::Entry;
use crate::ActiveTheme;
use crate::keymap::{ADD_TO_QUEUE_KEYS, PLAY_NEXT_KEYS, START_RADIO_KEYS, shortcut_label};
use crate::shell::action_menu::MenuCommand;
use crate::shell::instant_mix::MixSeed;
use crate::shell::{MenuTarget, Shell};
use crate::theme::gpui_text_style;
use crate::visual::hoverable_button;

const ACTIONS_ID: &str = "palette-actions";
const SONG_ACTIONS: [PaletteAction; 3] = [
    PaletteAction::StartRadio,
    PaletteAction::PlayNext,
    PaletteAction::AddToQueue,
];
const ALBUM_ACTIONS: [PaletteAction; 2] = [PaletteAction::PlayNext, PaletteAction::AddToQueue];
const ARTIST_ACTIONS: [PaletteAction; 1] = [PaletteAction::StartRadio];

const PADDING_X: f32 = 12.0;
const PADDING_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 7.0;
const ACTION_HEIGHT: f32 = 32.0;
const ACTION_PADDING_X: f32 = 12.0;
const ACTION_RADIUS: f32 = ACTION_HEIGHT / 2.0;
const ACTION_GAP: f32 = 7.0;
const ACTION_SIZE: f32 = 13.0;
const ACTION_WEIGHT: f32 = 600.0;
const SHORTCUT_SIZE: f32 = 12.0;
const SHORTCUT_WEIGHT: f32 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PaletteAction {
    StartRadio,
    PlayNext,
    AddToQueue,
}

impl PaletteAction {
    const fn label(self) -> &'static str {
        match self {
            Self::StartRadio => "Start radio",
            Self::PlayNext => "Play next",
            Self::AddToQueue => "Add to queue",
        }
    }

    const fn keys(self) -> &'static str {
        match self {
            Self::StartRadio => START_RADIO_KEYS,
            Self::PlayNext => PLAY_NEXT_KEYS,
            Self::AddToQueue => ADD_TO_QUEUE_KEYS,
        }
    }

    pub(in crate::shell) const fn row_id(self) -> &'static str {
        match self {
            Self::StartRadio => "palette-action-start-radio",
            Self::PlayNext => "palette-action-play-next",
            Self::AddToQueue => "palette-action-add-to-queue",
        }
    }

    pub(super) const fn available(entry: Entry) -> &'static [Self] {
        match entry {
            Entry::Song(_) | Entry::Lyrics(_) => &SONG_ACTIONS,
            Entry::Album(_) => &ALBUM_ACTIONS,
            Entry::Artist(_) => &ARTIST_ACTIONS,
        }
    }
}

enum Subject {
    Queue(MenuTarget),
    Radio(MixSeed),
}

impl CommandPalette {
    fn subject(&self, entry: Entry, action: PaletteAction) -> Option<Subject> {
        let found = self.found()?;
        let ranked = &found.ranked;
        Some(match (action, entry) {
            (PaletteAction::StartRadio, Entry::Song(index)) => Subject::Radio(MixSeed::Track(
                Box::new(ranked.tracks.get(index)?.item.clone()),
            )),
            (PaletteAction::StartRadio, Entry::Artist(index)) => {
                Subject::Radio(MixSeed::Artist(ranked.artists.get(index)?.item.id.clone()))
            }
            (PaletteAction::PlayNext | PaletteAction::AddToQueue, Entry::Song(index)) => {
                Subject::Queue(MenuTarget::Track {
                    track: Box::new(ranked.tracks.get(index)?.item.clone()),
                    entry: None,
                })
            }
            (PaletteAction::PlayNext | PaletteAction::AddToQueue, Entry::Album(index)) => {
                Subject::Queue(MenuTarget::Album(Box::new(
                    ranked.albums.get(index)?.item.clone(),
                )))
            }
            (PaletteAction::StartRadio, Entry::Lyrics(index)) => Subject::Radio(MixSeed::Track(
                Box::new(found.lyrics.get(index)?.track.clone()),
            )),
            (PaletteAction::PlayNext | PaletteAction::AddToQueue, Entry::Lyrics(index)) => {
                Subject::Queue(MenuTarget::Track {
                    track: Box::new(found.lyrics.get(index)?.track.clone()),
                    entry: None,
                })
            }
            (PaletteAction::StartRadio, Entry::Album(_))
            | (PaletteAction::PlayNext | PaletteAction::AddToQueue, Entry::Artist(_)) => {
                return None;
            }
        })
    }
}

impl Shell {
    pub(super) fn run_palette_action(&mut self, action: PaletteAction) {
        let Some(subject) = self.browser().and_then(|browser| {
            let entry = browser.palette.selected_entry()?;
            browser.palette.subject(entry, action)
        }) else {
            return;
        };
        self.close_command_palette();
        match subject {
            Subject::Radio(seed) => self.start_mix(seed),
            Subject::Queue(target) => {
                let command = match action {
                    PaletteAction::PlayNext => MenuCommand::PlayNext,
                    PaletteAction::StartRadio | PaletteAction::AddToQueue => {
                        MenuCommand::AddToQueue
                    }
                };
                self.play_menu_target(target, command);
            }
        }
    }
}

fn action_pill(action: PaletteAction, theme: &ActiveTheme, scale: f32) -> El {
    let colors = theme.panel_button_colors();
    hoverable_button(row(), &colors)
        .key(action.row_id())
        .h(ACTION_HEIGHT)
        .shrink_by(0.0)
        .px(ACTION_PADDING_X)
        .gap(ACTION_GAP)
        .items_center()
        .radius(ACTION_RADIUS)
        .border_layout()
        .border(theme.quiet_edge_width(), theme.quiet_edge().into())
        .motion(Spring::NONE)
        .cursor(Cursor::Pointer)
        .focusable(false)
        .preserve_focus_on_press(true)
        .on_press(move |shell: &mut Shell| shell.run_palette_action(action))
        .child(
            text(action.label())
                .motion(Spring::NONE)
                .font(gpui_text_style(ACTION_SIZE, ACTION_WEIGHT, scale))
                .color(colors.label.into()),
        )
        .child(
            text(shortcut_label(action.keys()))
                .motion(Spring::NONE)
                .font(gpui_text_style(SHORTCUT_SIZE, SHORTCUT_WEIGHT, scale))
                .color(theme.palette.muted_text.into()),
        )
}

pub(super) fn render(
    palette_state: &CommandPalette,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let entry = palette_state.selected_entry()?;
    Some(
        row()
            .key(ACTIONS_ID)
            .shrink_by(0.0)
            .px(PADDING_X)
            .pt(PADDING_TOP)
            .gap(ACTIONS_GAP)
            .children(
                PaletteAction::available(entry)
                    .iter()
                    .map(|action| action_pill(*action, theme, scale)),
            ),
    )
}
