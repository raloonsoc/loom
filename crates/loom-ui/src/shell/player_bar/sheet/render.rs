use rune::{
    Anim, Beat, Cursor, Cx, El, ScrollSpec, Spring, SurfaceFit, TextStyle, Transition, Tx, col, el,
    icon, row, text,
};

use loom_domain::Track;
use loom_subsonic::StarTarget;

use super::super::stream_status::{self, SHEET_STREAM_STATUS_KEY, StatusPlacement};
use super::super::view::{self, ControlSizes, PROGRESS_KEY, TABULAR_FEATURES, VOLUME_KEY};
use super::super::{Player, Sheet};
use super::divider;
use super::scale::{PanelLimits, SheetScale};
use super::{
    COLLAPSE_KEY, FAVORITE_KEY, PLAYING_COLUMN_KEY, SHEET_COVER_KEY, SHEET_KEY, TITLE_KEY,
    TRACK_REVEAL, TRACK_REVEAL_KEY,
};
use crate::ActiveTheme;
use crate::keymap::{CLOSE_NOW_PLAYING_KEYS, shortcut_keycaps};
use crate::shell::Shell;
use crate::shell::annotation_sync::{favorite_label, heart_color, heart_icon};
use crate::shell::cover_flight::{flying, now_playing_key};
use crate::shell::immersive::Immersion;
use crate::shell::library::Browser;
use crate::shell::title_bar::page_height;
use crate::theme::gpui_scaled_text_style;
use crate::visual::entrance::{entrance, rise};
use crate::visual::hoverable;
use crate::visual::{LineSlider, SliderRange, shadow_layer};
use crate::visual::{button_press, round_button_with};
use crate::{IconName, Palette};

const SHEET_COVER_LEFT_KEY: &str = "now-playing-cover-left";
const COLLAPSE_LABEL: &str = "Close now playing";
const TRACK_RISE: f32 = 12.0;
const TRACK_RISE_BEATS: [Beat; 2] = rise(TRACK_REVEAL, TRACK_RISE);
const ARTIST_SEPARATOR: &str = " · ";
const CONTROL_ICON_SIZE: f32 = 20.0;
const TOGGLE_SIZE: f32 = 62.0;
const TOGGLE_ICON_SIZE: f32 = 24.0;
const COVER_RADIUS: f32 = 26.0;
const COVER_SHADOW_OFFSET_Y: f32 = 24.0;
const COVER_SHADOW_BLUR: f32 = 48.0;
const PLACEHOLDER_ICON_SIZE: f32 = 64.0;
const TITLE_TOP: f32 = 24.0;
const TITLE_SIZE: f32 = 26.0;
const TITLE_LINE: f32 = 1.23;
const TITLE_TRACKING: f32 = -0.025;
const BOLD: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 15.0;
const NORMAL: f32 = 400.0;
const SUBTITLE_TOP: f32 = 2.0;
const FAVORITE_SIZE: f32 = 42.0;
const FAVORITE_ICON_SIZE: f32 = 20.0;
const FAVORITE_GAP: f32 = 12.0;
const STATUS_TOP: f32 = 10.0;
const PROGRESS_TOP: f32 = 18.0;
const TIME_SIZE: f32 = 12.0;
const TIMES_GAP: f32 = 8.0;
const TIME_ROOM: f32 = 48.0;
const CONTROLS_TOP: f32 = 16.0;
const CONTROLS_PADDING_X: f32 = 8.0;
const VOLUME_TOP: f32 = 20.0;
pub(super) const STACK_GAPS: f32 = TITLE_TOP + PROGRESS_TOP + CONTROLS_TOP + VOLUME_TOP;
const VOLUME_GAP: f32 = 12.0;
const VOLUME_ICON_SIZE: f32 = 16.0;
const COLLAPSE_INSET: f32 = 16.0;
const COLLAPSE_SIZE: f32 = 32.0;
const COLLAPSE_ICON_SIZE: f32 = 18.0;
const HALF: f32 = 0.5;

pub(in crate::shell) fn render(
    shell: &Shell,
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> Option<El> {
    let player = browser.player.as_ref()?;
    if player.sheet == Sheet::Closed {
        return None;
    }
    let (width, height) = (shell.page_width(cx), page_height(cx));
    let chosen = player.panel_draft.or(shell.settings.now_playing_panel);
    let scale = SheetScale::for_area(width, height, chosen, scale);
    let sheet = render_sheet(shell, browser, player, cx, theme, scale, immersion);
    let palette = &immersion.theme(theme).palette;
    let limits = PanelLimits::for_area(width, height);
    Some(sheet.child(divider::render(player, palette, scale, limits)))
}

fn render_sheet(
    shell: &Shell,
    browser: &Browser,
    player: &Player,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: SheetScale,
    immersion: Immersion,
) -> El {
    let theme = &immersion.theme(theme);
    let palette = &theme.palette;
    let sheet = el()
        .key(SHEET_KEY)
        .pin_frac(Some(0.0), Some(1.0 - immersion.shown), Some(0.0), None)
        .h_full()
        .motion(Spring::NONE)
        .transition(Transition::none())
        .hit()
        .wheel_passes_below()
        .on_background_press(|_: &mut Shell, tx: &mut Tx| tx.live_only());
    let sheet = if immersion.backdrop {
        sheet.opacity(immersion.shown).opacity_motion(Anim::INSTANT)
    } else {
        sheet.fill(palette.sheet_surface.into())
    };
    sheet
        .child(render_playing_column(
            shell, browser, player, cx, theme, scale,
        ))
        .children(shell.render_side_panel(
            cx,
            theme,
            scale,
            immersion.backdrop,
            immersion.chrome(palette.sheet_panel),
        ))
}

fn render_playing_column(
    shell: &Shell,
    browser: &Browser,
    player: &Player,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: SheetScale,
) -> El {
    let palette = &theme.palette;
    let column = col()
        .key(PLAYING_COLUMN_KEY)
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec::default())
        .transition(Transition::none())
        .child(render_collapse(palette));
    let Some(track) = player.current() else {
        return column;
    };
    let cover = track
        .cover_art
        .as_ref()
        .and_then(|id| browser.covers.image(id));
    let reveal = col()
        .key(TRACK_REVEAL_KEY)
        .w_full()
        .transition(Transition::none())
        .child(sheet_cover(player, track, cover, palette, scale))
        .child(render_heading(browser, player, track, cx, theme, scale));
    let reveal = entrance(
        format!("{TRACK_REVEAL_KEY}-{}", track.id),
        el().child(reveal),
        &TRACK_RISE_BEATS,
    );
    let stream_status = stream_status::render(
        player,
        SHEET_STREAM_STATUS_KEY,
        StatusPlacement::Sheet(scale),
        palette,
        scale.device(),
    );
    let status =
        stream_status.map(|status| row().pt(scale.px(STATUS_TOP)).items_center().child(status));
    let controls = el()
        .pt(scale.gap(CONTROLS_TOP))
        .px(scale.px(CONTROLS_PADDING_X))
        .w_full()
        .child(view::render_controls(
            player,
            palette,
            sheet_controls(scale),
            true,
            scale.device(),
        ));
    column.child(
        col()
            .min_h_frac(1.0)
            .w_full()
            .py(scale.column_padding())
            .items_center()
            .justify_center()
            .transition(Transition::none())
            .child(
                col()
                    .w(scale.column_width())
                    .max_w_full()
                    .transition(Transition::none())
                    .child(reveal)
                    .children(status)
                    .child(render_progress(shell, player, theme, scale))
                    .child(controls)
                    .child(render_volume(shell, player, theme, scale)),
            ),
    )
}

fn render_heading(
    browser: &Browser,
    player: &Player,
    track: &Track,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: SheetScale,
) -> El {
    let palette = &theme.palette;
    let subtitle = [track.artists.display.as_deref(), track.album.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(ARTIST_SEPARATOR);
    let title = player.sheet_title_marquee.render(
        &track.title,
        title_font(scale),
        palette.text,
        player.state,
        cx,
    );
    let subtitle = player.sheet_subtitle_marquee.render(
        &subtitle,
        scale.text(SUBTITLE_SIZE, NORMAL),
        palette.muted_text,
        player.state,
        cx,
    );
    row()
        .pt(scale.gap(TITLE_TOP))
        .w_full()
        .items_center()
        .gap(scale.px(FAVORITE_GAP))
        .child(
            col()
                .key(TITLE_KEY)
                .grow(1.0)
                .min_w(0.0)
                .child(title)
                .child(el().pt(scale.px(SUBTITLE_TOP)).w_full().child(subtitle)),
        )
        .child(render_favorite(browser, track, theme, scale))
}

fn render_favorite(browser: &Browser, track: &Track, theme: &ActiveTheme, scale: SheetScale) -> El {
    let owner = browser.id;
    let target = StarTarget::Track(track.id.clone());
    let known = track.favorite;
    let favorite = browser.annotations.favorite_for(&target, known);
    round_button_with(
        FAVORITE_KEY,
        scale.px(FAVORITE_SIZE),
        (heart_icon(favorite), scale.px(FAVORITE_ICON_SIZE)),
        heart_color(favorite, theme),
        favorite_label(favorite),
        theme,
    )
    .wheel_passes_below()
    .on_press(move |shell: &mut Shell, _: &mut Tx| shell.toggle_favorite(owner, &target, known))
}

fn title_font(scale: SheetScale) -> TextStyle {
    let size = scale.px(TITLE_SIZE);
    gpui_scaled_text_style(size, BOLD, TITLE_LINE, scale.device()).tracking(size * TITLE_TRACKING)
}

fn sheet_controls(scale: SheetScale) -> ControlSizes {
    ControlSizes {
        gap: 0.0,
        icon: scale.px(CONTROL_ICON_SIZE),
        toggle: scale.px(TOGGLE_SIZE),
        toggle_icon: scale.px(TOGGLE_ICON_SIZE),
    }
}

fn sheet_cover(
    player: &Player,
    track: &Track,
    cover: Option<&rune::Image>,
    palette: &Palette,
    scale: SheetScale,
) -> El {
    if player.sheet == Sheet::Closing {
        return el().key(SHEET_COVER_LEFT_KEY).w_full().aspect_ratio(1.0);
    }
    flying(
        render_cover(cover, palette, scale).key(SHEET_COVER_KEY),
        &now_playing_key(&track.id),
    )
}

fn render_collapse(palette: &Palette) -> El {
    el().pin(Some(COLLAPSE_INSET), Some(COLLAPSE_INSET), None, None)
        .transition(Transition::none())
        .child(button_press(
            hoverable(row(), palette)
                .key(COLLAPSE_KEY)
                .size(COLLAPSE_SIZE, COLLAPSE_SIZE)
                .shrink_by(0.0)
                .center()
                .radius(COLLAPSE_SIZE * HALF)
                .motion(Spring::NONE)
                .wheel_passes_below()
                .cursor(Cursor::Pointer)
                .role("button")
                .label(COLLAPSE_LABEL)
                .help(COLLAPSE_LABEL)
                .help_keys(shortcut_keycaps(CLOSE_NOW_PLAYING_KEYS))
                .on_press(|shell: &mut Shell, tx: &mut Tx| shell.collapse_now_playing(tx))
                .child(
                    icon(IconName::Collapse.icon(), COLLAPSE_ICON_SIZE).color(palette.text.into()),
                ),
        ))
}

pub(super) fn render_cover(
    cover: Option<&rune::Image>,
    palette: &Palette,
    scale: SheetScale,
) -> El {
    let frame = row()
        .w_full()
        .aspect_ratio(1.0)
        .center()
        .radius(scale.px(COVER_RADIUS))
        .motion(Spring::NONE)
        .fill(palette.icon_surface.into())
        .box_shadow(shadow_layer(
            scale.px(COVER_SHADOW_OFFSET_Y),
            scale.px(COVER_SHADOW_BLUR),
            0.0,
            palette.shadow.into(),
        ));
    match cover {
        Some(image) => frame.child(
            row()
                .w_full()
                .h_full()
                .radius(scale.px(COVER_RADIUS))
                .clip_corners([scale.px(COVER_RADIUS); 4])
                .motion(Spring::NONE)
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        ),
        None => frame.child(
            icon(IconName::Album.icon(), scale.px(PLACEHOLDER_ICON_SIZE))
                .color(palette.muted_text.into()),
        ),
    }
}

fn render_progress(shell: &Shell, player: &Player, theme: &ActiveTheme, scale: SheetScale) -> El {
    let palette = &theme.palette;
    let slider = SliderRange::new(0.0, 1.0, Some(super::super::view::PROGRESS_STEP)).map(|range| {
        LineSlider {
            range,
            value: player.progress.get(),
            disabled: player.duration().is_none(),
        }
        .render_live(
            PROGRESS_KEY,
            "Playback position",
            palette,
            &player.progress,
            &player.progress,
            Shell::on_progress_slider,
        )
        .wheel_passes_below()
    });
    let time = |label: &str| {
        text(label)
            .font(scale.text(TIME_SIZE, NORMAL))
            .font_features(TABULAR_FEATURES)
            .color(palette.muted_text.into())
    };
    let side = || row().w(0.0).grow(1.0).min_w(scale.px(TIME_ROOM));
    let elapsed = player.elapsed.get();
    let remaining = player.remaining.get();
    col()
        .pt(scale.gap(PROGRESS_TOP))
        .w_full()
        .transition(Transition::none())
        .child(el().w_full().children(slider))
        .child(
            row()
                .w_full()
                .items_center()
                .gap(scale.px(TIMES_GAP))
                .child(side().child(time(&elapsed).live_text(&player.elapsed)))
                .children(shell.render_playback_format(theme, scale))
                .child(
                    side()
                        .justify_end()
                        .child(time(&remaining).live_text(&player.remaining)),
                ),
        )
}

fn render_volume(shell: &Shell, player: &Player, theme: &ActiveTheme, scale: SheetScale) -> El {
    let palette = &theme.palette;
    let slider = SliderRange::new(
        0.0,
        f32::from(super::super::volume::MAX_VOLUME_PERCENT),
        Some(1.0),
    )
    .map(|range| {
        LineSlider {
            range,
            value: player.volume_level.get(),
            disabled: false,
        }
        .render_live(
            VOLUME_KEY,
            "Volume",
            palette,
            &player.volume_fraction,
            &player.volume_level,
            Shell::on_volume_slider,
        )
        .wheel_passes_below()
    });
    row()
        .pt(scale.gap(VOLUME_TOP))
        .w_full()
        .items_center()
        .gap(scale.px(VOLUME_GAP))
        .transition(Transition::none())
        .child(
            icon(IconName::Volume.icon(), scale.px(VOLUME_ICON_SIZE))
                .color(palette.muted_text.into()),
        )
        .child(el().grow(1.0).min_w(0.0).children(slider))
        .children(shell.render_playback_output(theme, scale))
}
