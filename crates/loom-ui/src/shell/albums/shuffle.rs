use rune::El;

use super::super::Shell;
use super::super::instant_mix::MixSeed;
use crate::visual::small_pill;
use crate::{ActiveTheme, IconName};

const SHUFFLE_ID: &str = "shuffle-library";
const SHUFFLE_LABEL: &str = "Shuffle library";

pub(super) fn button(theme: &ActiveTheme, scale: f32) -> El {
    small_pill(SHUFFLE_ID, IconName::Shuffle, SHUFFLE_LABEL, theme, scale)
        .on_press(|shell: &mut Shell| shell.start_mix(MixSeed::Library))
}
