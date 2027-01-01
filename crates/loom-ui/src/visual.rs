pub(crate) mod easing;
pub(crate) mod entrance;
mod glass;
mod help;
mod hover_ease;
mod line_slider;
mod marquee;
mod page_section;
mod page_transition;
mod pill;
mod playing_mark;
mod press;
mod rating_stars;
mod scroll_fade;
mod segmented;
mod selection;
mod shadow;
mod spinner;

pub use entrance::menu_entrance;
pub use glass::glass_surface;
pub(crate) use glass::{Pane, glass_pane, glass_panel, scrim};
pub(crate) use help::truncated_text;
pub(crate) use hover_ease::hover_motion;
pub use line_slider::{LineSlider, LineSliderEvent, SliderRange};
pub use marquee::Marquee;
pub(crate) use page_section::page_section_with;
pub use page_section::{page_section, status_text};
pub use page_transition::page_transition;
pub(crate) use pill::{
    PillKind, menu_pill, pill_button, round_button, round_button_with, small_menu_pill, small_pill,
    text_pill,
};
pub use playing_mark::playing_mark;
pub(crate) use press::{button_press, surface_press};
pub use rating_stars::rating_stars;
#[cfg(test)]
pub(crate) use scroll_fade::LYRICS_EDGE_FADE;
pub(crate) use scroll_fade::{EDGE_FADE, fade_edges, fade_lyrics_edges};
pub(crate) use segmented::disabled_segmented;
pub use segmented::{Choice, segmented};
pub(crate) use selection::{
    card_surface, hoverable, hoverable_button, outline_hovered, outline_selected,
};
pub use shadow::{shadow_layer, shadow_md, shadow_sm};

pub(crate) use playing_mark::{playing_bars, playing_heights};
pub(crate) use spinner::spinner;
