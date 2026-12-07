use gpui_kit::{AnyElement, Context, IntoElement};
use loom_domain::StartView;

use super::controls::{Choice, card, row, segmented};
use crate::app_shell::AppShell;

const CARD_TITLE: &str = "Library";
const CARD_SUBTITLE: &str = "Where Loom opens";
const START_VIEW_LABEL: &str = "Start on";
const START_VIEW_DESCRIPTION: &str = "The view shown when Loom connects";
pub(super) const START_ON_ARTISTS_ID: &str = "start-on-artists";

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
        id: START_ON_ARTISTS_ID,
        label: "Artists",
    },
];

impl AppShell {
    pub(super) fn render_general(&self, cx: &Context<Self>) -> AnyElement {
        card(
            CARD_TITLE,
            CARD_SUBTITLE,
            [row(
                START_VIEW_LABEL,
                Some(START_VIEW_DESCRIPTION),
                segmented(
                    START_VIEWS,
                    self.settings.start_view,
                    |shell, view, _, cx| {
                        shell.change_settings(|settings| settings.start_view = view, cx);
                    },
                    cx,
                ),
                cx,
            )],
            cx,
        )
        .into_any_element()
    }
}
