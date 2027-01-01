use std::time::Duration;

mod divider;
mod render;
mod scale;
mod state;

pub(super) use render::render;
pub(in crate::shell) use scale::SheetScale;

pub(in crate::shell) const SHEET_KEY: &str = "now-playing-sheet";
pub(in crate::shell) const COLLAPSE_KEY: &str = "now-playing-collapse";
pub(in crate::shell) const NOW_PLAYING_LABEL: &str = "Now playing";
pub(in crate::shell) const SHEET_SLIDE: Duration = Duration::from_millis(320);
pub(in crate::shell) const TRACK_REVEAL_KEY: &str = "now-playing-track";
pub(in crate::shell) const TRACK_REVEAL: Duration = Duration::from_millis(420);
pub(in crate::shell) const PLAYING_COLUMN_KEY: &str = "now-playing-column";
pub(in crate::shell) const TITLE_KEY: &str = "now-playing-title";
pub(in crate::shell) const FAVORITE_KEY: &str = "now-playing-favorite";
pub(in crate::shell) const SHEET_COVER_KEY: &str = "now-playing-cover";

#[cfg(test)]
mod tests;
