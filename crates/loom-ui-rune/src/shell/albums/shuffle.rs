use rune::{Cx, El, Tx};

use super::super::Shell;
use super::super::instant_mix::MixSeed;
use crate::{IconName, Palette, header_button};

const SHUFFLE_ID: &str = "shuffle-library";
const SHUFFLE_LABEL: &str = "Shuffle library";

pub(super) fn button(cx: &Cx<Shell>, palette: &Palette) -> El {
    header_button(
        SHUFFLE_ID,
        IconName::Shuffle,
        SHUFFLE_LABEL,
        palette,
        cx,
        |shell: &mut Shell, _: &mut Tx| shell.start_mix(MixSeed::Library),
    )
}
