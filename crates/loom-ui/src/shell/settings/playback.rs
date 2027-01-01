use loom_domain::{
    Bitrate, Crossfade, Decibels, ModeMemory, Normalization, NormalizationMode, SpatialAudio,
    StreamFormat, StreamQuality,
};
use rune::{El, Tx, row, text};

use super::super::player_bar::Player;
use super::controls::{Press, card, row as setting_row, switch};
use crate::theme::gpui_text_style;
use crate::{
    ActiveTheme, Choice, LineSlider, LineSliderEvent, Palette, Shell, SliderRange, segmented,
};

const MEMORY_LABEL: &str = "Remember shuffle and repeat";
const MEMORY_DESCRIPTION: &str = "Restore them the next time Loom opens";
const QUALITY_LABEL: &str = "Streaming quality";
const QUALITY_DESCRIPTION: &str =
    "Bitrate cap in kbps for every server. Lower caps save data on slow connections";
const FORMAT_LABEL: &str = "Transcoding format";
const FORMAT_DESCRIPTION: &str = "The server converts tracks to this format";
const NORMALIZATION_LABEL: &str = "Volume normalization";
const NORMALIZATION_DESCRIPTION: &str =
    "Even out loudness with ReplayGain. Auto uses album gain while an album plays in order";
const SPATIAL_AUDIO_LABEL: &str = "Dolby Atmos";
const SPATIAL_AUDIO_DESCRIPTION: &str = "Play Atmos and surround with the Apple player at Original \
     quality. Automatic uses it on built-in speakers, Bluetooth and surround outputs";
const VOLUME_LABEL: &str = "Volume";
const VOLUME_DESCRIPTION: &str = "Changes the player volume. Loom opens at the last volume used";
const CROSSFADE_LABEL: &str = "Crossfade";
const CROSSFADE_DESCRIPTION: &str = "Overlaps the end of a song with the next one";
const CROSSFADE_OFF: &str = "Off";
const PREAMP_LABEL: &str = "Preamp";
const PREAMP_DESCRIPTION: &str = "Extra gain added on top of ReplayGain";
const VOLUME_UNIT: &str = "%";
const DECIBEL_UNIT: &str = " dB";
const SECONDS_UNIT: &str = " s";

pub(super) const VOLUME_SETTING_ID: &str = "volume-setting";
pub(super) const CROSSFADE_ID: &str = "crossfade";
pub(super) const PREAMP_ID: &str = "normalization-preamp";
const REMEMBER_MODES_ID: &str = "remember-modes";

const BITRATES: [Choice<Option<Bitrate>>; 5] = [
    Choice {
        value: None,
        id: "quality-original",
        label: "Original",
    },
    Choice {
        value: Some(Bitrate::KBPS_192),
        id: "quality-192",
        label: "192",
    },
    Choice {
        value: Some(Bitrate::KBPS_128),
        id: "quality-128",
        label: "128",
    },
    Choice {
        value: Some(Bitrate::KBPS_96),
        id: "quality-96",
        label: "96",
    },
    Choice {
        value: Some(Bitrate::KBPS_64),
        id: "quality-64",
        label: "64",
    },
];

const FORMATS: [Choice<StreamFormat>; 2] = [
    Choice {
        value: StreamFormat::Opus,
        id: "format-opus",
        label: "Opus",
    },
    Choice {
        value: StreamFormat::Mp3,
        id: "format-mp3",
        label: "MP3",
    },
];

const NORMALIZATIONS: [Choice<NormalizationMode>; 4] = [
    Choice {
        value: NormalizationMode::Off,
        id: "normalization-off",
        label: "Off",
    },
    Choice {
        value: NormalizationMode::Track,
        id: "normalization-track",
        label: "Track",
    },
    Choice {
        value: NormalizationMode::Album,
        id: "normalization-album",
        label: "Album",
    },
    Choice {
        value: NormalizationMode::Automatic,
        id: "normalization-automatic",
        label: "Auto",
    },
];

const SPATIAL_AUDIO_CHOICES: [Choice<SpatialAudio>; 3] = [
    Choice {
        value: SpatialAudio::Automatic,
        id: "spatial-audio-automatic",
        label: "Automatic",
    },
    Choice {
        value: SpatialAudio::Always,
        id: "spatial-audio-always",
        label: "Always",
    },
    Choice {
        value: SpatialAudio::Off,
        id: "spatial-audio-off",
        label: "Off",
    },
];

const VOLUME_MIN: f32 = 0.0;
const VOLUME_MAX: f32 = 100.0;
const VOLUME_STEP: f32 = 1.0;
const PREAMP_MIN: f32 = -12.0;
const PREAMP_MAX: f32 = 12.0;
const PREAMP_STEP: f32 = 1.0;
const CROSSFADE_MIN: f32 = 0.0;
const CROSSFADE_STEP: f32 = 1.0;
const SLIDER_WIDTH: f32 = 160.0;
const SLIDER_GAP: f32 = 12.0;
const VALUE_WIDTH: f32 = 36.0;
const VALUE_TEXT_SIZE: f32 = 12.0;
const NORMAL_TEXT_WEIGHT: f32 = 400.0;

pub(super) fn render(shell: &Shell, theme: &ActiveTheme, scale: f32) -> El {
    let settings = shell.settings;
    let palette = &theme.palette;
    let mut rows = vec![
        volume_row(shell, palette, scale),
        setting_row(
            MEMORY_LABEL,
            Some(MEMORY_DESCRIPTION),
            switch(
                REMEMBER_MODES_ID,
                settings.mode_memory == ModeMemory::Remember,
                palette,
                Press::Enabled(on_toggle_memory),
            ),
            palette,
            scale,
        ),
        setting_row(
            QUALITY_LABEL,
            Some(QUALITY_DESCRIPTION),
            segmented(
                BITRATES,
                settings.stream_quality.bitrate(),
                theme,
                scale,
                on_select_bitrate,
            ),
            palette,
            scale,
        ),
    ];
    if let Some(format) = settings.stream_quality.format() {
        rows.push(setting_row(
            FORMAT_LABEL,
            Some(FORMAT_DESCRIPTION),
            segmented(FORMATS, format, theme, scale, on_select_format),
            palette,
            scale,
        ));
    }
    if shell.player().is_some_and(Player::offers_spatial_audio) {
        rows.push(setting_row(
            SPATIAL_AUDIO_LABEL,
            Some(SPATIAL_AUDIO_DESCRIPTION),
            segmented(
                SPATIAL_AUDIO_CHOICES,
                settings.spatial_audio,
                theme,
                scale,
                on_select_spatial_audio,
            ),
            palette,
            scale,
        ));
    }
    rows.push(crossfade_row(shell, palette, scale));
    rows.push(setting_row(
        NORMALIZATION_LABEL,
        Some(NORMALIZATION_DESCRIPTION),
        segmented(
            NORMALIZATIONS,
            settings.normalization.mode,
            theme,
            scale,
            on_select_normalization,
        ),
        palette,
        scale,
    ));
    if settings.normalization.mode != NormalizationMode::Off {
        rows.push(preamp_row(shell, palette, scale));
    }
    card(rows, palette)
}

struct SliderSpec {
    key: &'static str,
    title: &'static str,
    description: &'static str,
    label: String,
    min: f32,
    max: f32,
    step: f32,
    value: f32,
    on_event: fn(&mut Shell, LineSliderEvent, &mut Tx),
}

fn volume_row(shell: &Shell, palette: &Palette, scale: f32) -> El {
    let value = shell
        .settings_ui
        .volume_draft
        .unwrap_or(f32::from(shell.settings.volume.percent()));
    let label = format!("{}{VOLUME_UNIT}", shell.settings.volume.percent());
    slider_row(
        SliderSpec {
            key: VOLUME_SETTING_ID,
            title: VOLUME_LABEL,
            description: VOLUME_DESCRIPTION,
            label,
            min: VOLUME_MIN,
            max: VOLUME_MAX,
            step: VOLUME_STEP,
            value,
            on_event: on_volume_event,
        },
        palette,
        scale,
    )
}

fn crossfade_row(shell: &Shell, palette: &Palette, scale: f32) -> El {
    let saved = shell.settings.crossfade;
    let draft = shell.settings_ui.crossfade_draft;
    slider_row(
        SliderSpec {
            key: CROSSFADE_ID,
            title: CROSSFADE_LABEL,
            description: CROSSFADE_DESCRIPTION,
            label: crossfade_label(draft.and_then(crossfade_at).unwrap_or(saved)),
            min: CROSSFADE_MIN,
            max: f32::from(Crossfade::MAX_SECONDS),
            step: CROSSFADE_STEP,
            value: draft.unwrap_or_else(|| f32::from(saved.seconds())),
            on_event: on_crossfade_event,
        },
        palette,
        scale,
    )
}

fn crossfade_label(crossfade: Crossfade) -> String {
    if crossfade == Crossfade::OFF {
        return CROSSFADE_OFF.to_owned();
    }
    format!("{}{SECONDS_UNIT}", crossfade.seconds())
}

fn crossfade_at(value: f32) -> Option<Crossfade> {
    (0..=Crossfade::MAX_SECONDS)
        .find(|seconds| f32::from(*seconds) >= value.round())
        .and_then(|seconds| Crossfade::try_from(seconds).ok())
}

fn preamp_row(shell: &Shell, palette: &Palette, scale: f32) -> El {
    let normalization = shell.settings.normalization;
    let value = shell
        .settings_ui
        .preamp_draft
        .unwrap_or_else(|| normalization.preamp.value());
    let label = format!("{}{DECIBEL_UNIT}", normalization.preamp.value());
    slider_row(
        SliderSpec {
            key: PREAMP_ID,
            title: PREAMP_LABEL,
            description: PREAMP_DESCRIPTION,
            label,
            min: PREAMP_MIN,
            max: PREAMP_MAX,
            step: PREAMP_STEP,
            value,
            on_event: on_preamp_event,
        },
        palette,
        scale,
    )
}

fn slider_row(spec: SliderSpec, palette: &Palette, scale: f32) -> El {
    let slider = slider(&spec, palette);
    setting_row(
        spec.title,
        Some(spec.description),
        row()
            .items_center()
            .gap(SLIDER_GAP)
            .child(row().w(SLIDER_WIDTH).child(slider))
            .child(
                row().w(VALUE_WIDTH).child(
                    text(spec.label)
                        .font(gpui_text_style(VALUE_TEXT_SIZE, NORMAL_TEXT_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                ),
            ),
        palette,
        scale,
    )
}

fn slider(spec: &SliderSpec, palette: &Palette) -> El {
    let Some(range) = SliderRange::new(spec.min, spec.max, Some(spec.step)) else {
        return row();
    };
    LineSlider {
        range,
        value: spec.value,
        disabled: false,
    }
    .render(spec.key, spec.title, palette, spec.on_event)
}

fn on_volume_event(shell: &mut Shell, event: LineSliderEvent, tx: &mut Tx) {
    match event {
        LineSliderEvent::Change(value) => shell.on_settings_volume_slider(value, false, tx),
        LineSliderEvent::Release(value) => shell.on_settings_volume_slider(value, true, tx),
    }
}

fn on_crossfade_event(shell: &mut Shell, event: LineSliderEvent, _tx: &mut Tx) {
    match event {
        LineSliderEvent::Change(value) => shell.settings_ui.crossfade_draft = Some(value),
        LineSliderEvent::Release(value) => {
            shell.settings_ui.crossfade_draft = None;
            if let Some(crossfade) = crossfade_at(value) {
                shell.set_crossfade(crossfade);
            }
        }
    }
}

fn on_preamp_event(shell: &mut Shell, event: LineSliderEvent, _tx: &mut Tx) {
    match event {
        LineSliderEvent::Change(value) => shell.settings_ui.preamp_draft = Some(value),
        LineSliderEvent::Release(value) => {
            shell.settings_ui.preamp_draft = None;
            if let Ok(preamp) = Decibels::try_from(value) {
                shell.set_normalization(Normalization {
                    preamp,
                    ..shell.settings.normalization
                });
            }
        }
    }
}

fn on_toggle_memory(shell: &mut Shell, _tx: &mut Tx) {
    let next = match shell.settings.mode_memory {
        ModeMemory::Remember => ModeMemory::Forget,
        ModeMemory::Forget => ModeMemory::Remember,
    };
    shell.set_mode_memory(next);
}

fn on_select_bitrate(shell: &mut Shell, bitrate: Option<Bitrate>, _tx: &mut Tx) {
    let quality = match bitrate {
        None => StreamQuality::Original,
        Some(bitrate) => StreamQuality::Capped {
            bitrate,
            format: shell
                .settings
                .stream_quality
                .format()
                .unwrap_or(StreamFormat::Opus),
        },
    };
    shell.set_stream_quality(quality);
}

fn on_select_format(shell: &mut Shell, format: StreamFormat, _tx: &mut Tx) {
    let quality = match shell.settings.stream_quality {
        StreamQuality::Original => StreamQuality::Original,
        StreamQuality::Capped { bitrate, .. } => StreamQuality::Capped { bitrate, format },
    };
    shell.set_stream_quality(quality);
}

fn on_select_spatial_audio(shell: &mut Shell, spatial_audio: SpatialAudio, _tx: &mut Tx) {
    shell.set_spatial_audio(spatial_audio);
}

fn on_select_normalization(shell: &mut Shell, mode: NormalizationMode, _tx: &mut Tx) {
    shell.set_normalization(Normalization {
        mode,
        ..shell.settings.normalization
    });
}
