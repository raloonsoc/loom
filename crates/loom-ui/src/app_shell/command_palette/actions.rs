use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use loom_domain::Track;

use super::entries::Entry;
use super::{CommandPalette, Results};
use crate::app_shell::action_menu::MenuTarget;
use crate::app_shell::instant_mix::MixSeed;
use crate::app_shell::player_bar::PlayerBar;
use crate::keymap::{ADD_TO_QUEUE_KEYS, PLAY_NEXT_KEYS, START_RADIO_KEYS, shortcut_label};
use crate::theme::palette;

const ACTIONS_HEADING: &str = "ACTIONS";
const SONG_ACTIONS: [PaletteAction; 3] = [
    PaletteAction::StartRadio,
    PaletteAction::PlayNext,
    PaletteAction::AddToQueue,
];
const ALBUM_ACTIONS: [PaletteAction; 2] = [PaletteAction::PlayNext, PaletteAction::AddToQueue];
const ARTIST_ACTIONS: [PaletteAction; 1] = [PaletteAction::StartRadio];

const SECTION_PADDING_TOP: f32 = 6.0;
const HEADING_PADDING_X: f32 = 10.0;
const HEADING_PADDING_BOTTOM: f32 = 4.0;
const HEADING_SIZE: f32 = 11.0;
const ACTION_HEIGHT: f32 = 30.0;
const ACTION_PADDING_X: f32 = 10.0;
const ACTION_RADIUS: f32 = 8.0;
const ACTION_SIZE: f32 = 13.0;
const SHORTCUT_SIZE: f32 = 11.0;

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

    pub(in crate::app_shell) const fn row_id(self) -> &'static str {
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
        let Results::Ready { found, .. } = &self.results else {
            return None;
        };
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

    pub(super) fn run_action(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(subject) = self
            .selected_entry()
            .and_then(|entry| self.subject(entry, action))
        else {
            return;
        };
        self.close(window, cx);
        match subject {
            Subject::Radio(seed) => self.services.mix.update(cx, |mix, cx| mix.start(seed, cx)),
            Subject::Queue(target) => self.services.menu.update(cx, |menu, cx| {
                let apply: fn(&mut PlayerBar, Vec<Track>) = match action {
                    PaletteAction::PlayNext => PlayerBar::play_next,
                    PaletteAction::StartRadio | PaletteAction::AddToQueue => {
                        PlayerBar::add_to_queue
                    }
                };
                menu.with_tracks(&target, cx, apply);
            }),
        }
    }

    pub(super) fn render_actions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let actions = PaletteAction::available(self.selected_entry()?);
        let rows = actions.iter().map(|&action| {
            div()
                .id(action.row_id())
                .test_support()
                .h(px(ACTION_HEIGHT))
                .px(px(ACTION_PADDING_X))
                .flex()
                .items_center()
                .justify_between()
                .rounded(px(ACTION_RADIUS))
                .text_size(px(ACTION_SIZE))
                .cursor_pointer()
                .hover(|row| row.bg(palette(cx).hover_background))
                .on_click(cx.listener(move |palette, _, window, cx| {
                    palette.run_action(action, window, cx);
                }))
                .child(action.label())
                .child(
                    div()
                        .text_size(px(SHORTCUT_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(shortcut_label(action.keys(), cx)),
                )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .pt(px(SECTION_PADDING_TOP))
                .child(
                    div()
                        .px(px(HEADING_PADDING_X))
                        .pb(px(HEADING_PADDING_BOTTOM))
                        .text_size(px(HEADING_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(ACTIONS_HEADING),
                )
                .children(rows)
                .into_any_element(),
        )
    }
}
