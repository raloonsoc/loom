use loom_domain::{Settings, StartView};
use rune::{El, Tx};

use super::controls::{card, row};
use crate::{ActiveTheme, Choice, Palette, Shell, segmented};

const CARD_TITLE: &str = "Library";
const CARD_SUBTITLE: &str = "Where Loom opens";
const START_ON_LABEL: &str = "Start on";
const START_ON_DESCRIPTION: &str = "The view shown when Loom connects";

const START_VIEWS: [Choice<StartView>; 3] = [
    Choice {
        value: StartView::Home,
        id: "start-on-home",
        label: "Listen now",
    },
    Choice {
        value: StartView::Albums,
        id: "start-on-albums",
        label: "Albums",
    },
    Choice {
        value: StartView::Artists,
        id: "start-on-artists",
        label: "Artists",
    },
];

pub(super) fn render(shell: &Shell, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    card(
        CARD_TITLE,
        CARD_SUBTITLE,
        [start_on_row(shell.settings.start_view, palette, scale)],
        palette,
        scale,
    )
}

fn start_on_row(selected: StartView, palette: &Palette, scale: f32) -> El {
    row(
        START_ON_LABEL,
        Some(START_ON_DESCRIPTION),
        segmented(
            START_VIEWS,
            selected,
            palette,
            scale,
            |shell: &mut Shell, view: StartView, _tx: &mut Tx| {
                shell.change_settings(|settings: &mut Settings| settings.start_view = view);
            },
        ),
        palette,
        scale,
    )
}
