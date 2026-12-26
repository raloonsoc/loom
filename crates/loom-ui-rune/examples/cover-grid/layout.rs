use std::borrow::Cow;

use rune::{
    Align, Color, Cx, El, ScrollPos, ScrollSpec, SurfaceFit, Tx, col, el, row, text, text_input,
};

use crate::{
    CARD_BACKGROUND, CARD_BORDER, CARD_BORDER_COLOR, CARD_PADDING, CARD_RADIUS, CARD_TEXT_GAP,
    COLUMN_GAP, COVER_PLACEHOLDER, COVER_RADIUS, COVER_TEXT_GAP, FILTER_BAR_KEY, FILTER_GAP,
    FILTER_HEIGHT, FILTER_KEY, FILTER_LABEL, FILTER_PADDING_X, FILTER_PLACEHOLDER, FILTER_RADIUS,
    FILTER_STYLE, FILTER_WIDTH, GRID_KEY, Grid, INPUT_BACKGROUND, INPUT_BORDER, LINE_HEIGHT_FACTOR,
    MAX_COLUMNS, MIN_TILE_WIDTH, NAME_SIZE, NAME_STYLE, PAGE_PADDING, ROW_GAP, SCROLL_KEY,
    SIDEBAR_WIDTH, SUBTITLE_SIZE, SUBTITLE_STYLE, SURFACE, TEXT_MUTED, TEXT_PRIMARY,
};

pub(super) fn view(s: &Grid, cx: &mut Cx<Grid>) -> El {
    let viewport_width = cx.window_size().0;
    let (columns, card_width) = grid_layout(viewport_width);
    let cover_pt = cover_size(card_width);
    let cell_height = card_height(card_width);
    let filter = text_input(&s.filter, FILTER_STYLE)
        .key(FILTER_KEY)
        .label(FILTER_LABEL)
        .single_line()
        .focusable(true)
        .w(FILTER_WIDTH)
        .h(FILTER_HEIGHT)
        .px(FILTER_PADDING_X)
        .align_y(Align::Center)
        .radius(FILTER_RADIUS)
        .fill(Color::srgb(INPUT_BACKGROUND))
        .border(CARD_BORDER, Color::srgb(INPUT_BORDER))
        .color(Color::srgb(TEXT_PRIMARY))
        .placeholder(FILTER_PLACEHOLDER, Color::srgb(TEXT_MUTED))
        .on_edit(|s: &mut Grid| &mut s.filter)
        .on_input_change(|s: &mut Grid, tx: &mut Tx| s.refilter(tx));
    let grid = col()
        .key(GRID_KEY)
        .w_full()
        .gaps(ROW_GAP, COLUMN_GAP)
        .virtual_grid(
            s.shown.len(),
            (card_width, cell_height),
            |s: &Grid, index| Cow::Borrowed(s.albums[s.shown[index]].key.as_str()),
            move |s: &Grid, index| tile(s, index, card_width, cover_pt),
        )
        .virtual_grid_cols(columns)
        .virtual_rows_version(s.shown_version)
        .on_visible_rows(move |s: &mut Grid, range| s.visible_rows_changed(range, columns));
    let scroll = col()
        .key(SCROLL_KEY)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .on_scroll_offset_state(|s: &mut Grid, pos: ScrollPos, tx: &mut Tx| {
            s.scroll_offset_changed(pos.max[1]);
            tx.live_only();
        })
        .child(grid);
    col()
        .w_full()
        .h_full()
        .fill(Color::srgb(SURFACE))
        .pt(PAGE_PADDING)
        .pl(SIDEBAR_WIDTH + PAGE_PADDING)
        .pr(PAGE_PADDING)
        .pb(0.0)
        .gap(FILTER_GAP)
        .child(
            row()
                .key(FILTER_BAR_KEY)
                .w_full()
                .h(FILTER_HEIGHT)
                .items_center()
                .child(filter),
        )
        .child(scroll)
        .on_layout_tx(move |s: &mut Grid, _rect: [f32; 4], tx: &mut Tx| {
            if !s.layout_changed(cover_pt, columns, tx.scale()) {
                tx.live_only();
            }
        })
}

fn tile(s: &Grid, shown_index: usize, card_width: f32, cover_pt: f32) -> El {
    let album_index = s.shown[shown_index];
    let album = &s.albums[album_index];
    let cover_index = album_index % s.cover_images.len();
    let cover = el()
        .size(cover_pt, cover_pt)
        .shrink_by(0.0)
        .radius(COVER_RADIUS)
        .mb(COVER_TEXT_GAP)
        .fill(Color::srgb(COVER_PLACEHOLDER));
    let cover = match s.retained.fallback_image(cover_index) {
        Some(image) => cover.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => cover,
    };
    let cover = match s.retained.image(cover_index) {
        Some(image) => cover.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => cover,
    };
    col()
        .key(album.key.as_str())
        .w(card_width)
        .padding(CARD_PADDING)
        .border_layout()
        .border(CARD_BORDER, Color::srgb(CARD_BORDER_COLOR))
        .radius(CARD_RADIUS)
        .fill(Color::srgb(CARD_BACKGROUND))
        .gap(CARD_TEXT_GAP)
        .child(cover)
        .child(
            text(album.title.as_str())
                .font(NAME_STYLE)
                .color(Color::srgb(TEXT_PRIMARY))
                .truncate(),
        )
        .child(
            text(album.artist.as_str())
                .font(SUBTITLE_STYLE)
                .color(Color::srgb(TEXT_MUTED))
                .truncate(),
        )
}

pub(super) fn grid_layout(viewport_width: f32) -> (usize, f32) {
    let available = viewport_width - SIDEBAR_WIDTH - 2.0 * PAGE_PADDING;
    let mut columns = 0_usize;
    let mut row_width = 0.0_f32;
    while columns < MAX_COLUMNS {
        let next_width = if columns == 0 {
            MIN_TILE_WIDTH
        } else {
            row_width + COLUMN_GAP + MIN_TILE_WIDTH
        };
        if columns > 0 && next_width > available {
            break;
        }
        row_width = next_width;
        columns += 1;
    }
    let columns = columns.max(1);
    let count = u16::try_from(columns).unwrap_or(1);
    let gaps = f32::from(count - 1) * COLUMN_GAP;
    let card_width = ((available - gaps) / f32::from(count)).max(MIN_TILE_WIDTH);
    (columns, card_width)
}

pub(super) fn cover_size(card_width: f32) -> f32 {
    card_width - 2.0 * (CARD_PADDING + CARD_BORDER)
}

pub(super) fn card_height(card_width: f32) -> f32 {
    let cover = cover_size(card_width);
    let text_block =
        NAME_SIZE * LINE_HEIGHT_FACTOR + CARD_TEXT_GAP + SUBTITLE_SIZE * LINE_HEIGHT_FACTOR;
    2.0 * (CARD_PADDING + CARD_BORDER) + cover + COVER_TEXT_GAP + CARD_TEXT_GAP + text_block
}
