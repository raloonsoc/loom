use rune::El;

pub(crate) const EDGE_FADE: f32 = 24.0;
pub(crate) const LYRICS_EDGE_FADE: f32 = 48.0;

pub(crate) fn fade_edges(viewport: El) -> El {
    viewport.scroll_edge_fade(EDGE_FADE)
}

pub(crate) fn fade_lyrics_edges(viewport: El) -> El {
    viewport.scroll_edge_fade(LYRICS_EDGE_FADE)
}
