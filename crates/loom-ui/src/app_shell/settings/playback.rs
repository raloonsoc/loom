use gpui_kit::component::slider::SliderState;
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement, IntoElement, ParentElement, Styled,
    TestSupportExt, div, px,
};
use loom_domain::{
    Bitrate, ModeMemory, Normalization, NormalizationMode, StreamFormat, StreamQuality,
};

use super::controls::{Choice, card, row, segmented, switch};
use crate::app_shell::AppShell;
use crate::app_shell::line_slider::render_line;
use crate::theme::palette;

const CARD_TITLE: &str = "Playback";
const CARD_SUBTITLE: &str = "Applies to every server";
const VOLUME_LABEL: &str = "Volume at startup";
const VOLUME_DESCRIPTION: &str = "Loom starts playing at this volume";
const MODES_LABEL: &str = "Remember shuffle and repeat";
const MODES_DESCRIPTION: &str = "Restore them the next time Loom opens";
pub(super) const STARTUP_VOLUME_ID: &str = "startup-volume";
pub(super) const REMEMBER_MODES_ID: &str = "remember-modes";
const PERCENT_SUFFIX: &str = "%";
const QUALITY_LABEL: &str = "Streaming quality";
const QUALITY_DESCRIPTION: &str = "Lower bitrates save data on slow or metered connections";
const FORMAT_LABEL: &str = "Transcoding format";
const FORMAT_DESCRIPTION: &str = "The server converts tracks to this format";
pub(super) const ORIGINAL_QUALITY_ID: &str = "quality-original";
pub(super) const CAP_128_ID: &str = "quality-128";
pub(super) const OPUS_FORMAT_ID: &str = "format-opus";
const DEFAULT_FORMAT: StreamFormat = StreamFormat::Mp3;
const NORMALIZATION_LABEL: &str = "Volume normalization";
const NORMALIZATION_DESCRIPTION: &str =
    "Even out loudness with ReplayGain. Automatic uses album gain while an album plays in order";
const PREAMP_LABEL: &str = "Preamp";
const PREAMP_DESCRIPTION: &str = "Extra gain added on top of ReplayGain";
const DECIBEL_SUFFIX: &str = " dB";
pub(super) const PREAMP_ID: &str = "normalization-preamp";
pub(super) const TRACK_NORMALIZATION_ID: &str = "normalization-track";
pub(super) const NORMALIZATION_OFF_ID: &str = "normalization-off";

const NORMALIZATIONS: [Choice<NormalizationMode>; 4] = [
    Choice {
        value: NormalizationMode::Off,
        id: NORMALIZATION_OFF_ID,
        label: "Off",
    },
    Choice {
        value: NormalizationMode::Track,
        id: TRACK_NORMALIZATION_ID,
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
        label: "Automatic",
    },
];

const BITRATES: [Choice<Option<Bitrate>>; 5] = [
    Choice {
        value: None,
        id: ORIGINAL_QUALITY_ID,
        label: "Original",
    },
    Choice {
        value: Some(Bitrate::KBPS_320),
        id: "quality-320",
        label: "320 kbps",
    },
    Choice {
        value: Some(Bitrate::KBPS_192),
        id: "quality-192",
        label: "192 kbps",
    },
    Choice {
        value: Some(Bitrate::KBPS_128),
        id: CAP_128_ID,
        label: "128 kbps",
    },
    Choice {
        value: Some(Bitrate::KBPS_96),
        id: "quality-96",
        label: "96 kbps",
    },
];

const FORMATS: [Choice<StreamFormat>; 2] = [
    Choice {
        value: StreamFormat::Mp3,
        id: "format-mp3",
        label: "MP3",
    },
    Choice {
        value: StreamFormat::Opus,
        id: OPUS_FORMAT_ID,
        label: "Opus",
    },
];

const VOLUME_WIDTH: f32 = 160.0;
const VOLUME_GAP: f32 = 12.0;
const VOLUME_LABEL_WIDTH: f32 = 36.0;
const VOLUME_LABEL_SIZE: f32 = 12.0;

impl AppShell {
    pub(super) fn render_playback(&self, cx: &Context<Self>) -> AnyElement {
        let volume = format!("{}{PERCENT_SUFFIX}", self.settings.volume.percent());
        let rows = [
            slider_row(
                VOLUME_LABEL,
                VOLUME_DESCRIPTION,
                STARTUP_VOLUME_ID,
                &self.controls.startup_volume,
                volume,
                cx,
            ),
            self.render_mode_memory(cx),
            self.render_quality(cx),
        ]
        .into_iter()
        .chain(self.render_format(cx))
        .chain([self.render_normalization(cx)])
        .chain(self.render_preamp(cx));
        card(CARD_TITLE, CARD_SUBTITLE, rows, cx).into_any_element()
    }

    fn render_mode_memory(&self, cx: &Context<Self>) -> AnyElement {
        row(
            MODES_LABEL,
            Some(MODES_DESCRIPTION),
            switch(
                REMEMBER_MODES_ID,
                self.settings.mode_memory == ModeMemory::Remember,
                |shell, cx| {
                    let memory = match shell.settings.mode_memory {
                        ModeMemory::Remember => ModeMemory::Forget,
                        ModeMemory::Forget => ModeMemory::Remember,
                    };
                    shell.set_mode_memory(memory, cx);
                },
                cx,
            ),
            cx,
        )
    }

    fn render_quality(&self, cx: &Context<Self>) -> AnyElement {
        row(
            QUALITY_LABEL,
            Some(QUALITY_DESCRIPTION),
            segmented(
                BITRATES,
                self.settings.stream_quality.bitrate(),
                |shell, bitrate, _, cx| {
                    let format = shell
                        .settings
                        .stream_quality
                        .format()
                        .unwrap_or(DEFAULT_FORMAT);
                    let quality = bitrate.map_or(StreamQuality::Original, |bitrate| {
                        StreamQuality::Capped { bitrate, format }
                    });
                    shell.set_stream_quality(quality, cx);
                },
                cx,
            ),
            cx,
        )
    }

    fn render_format(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let format = self.settings.stream_quality.format()?;
        Some(row(
            FORMAT_LABEL,
            Some(FORMAT_DESCRIPTION),
            segmented(
                FORMATS,
                format,
                |shell, format, _, cx| {
                    let quality = match shell.settings.stream_quality {
                        StreamQuality::Capped { bitrate, .. } => {
                            StreamQuality::Capped { bitrate, format }
                        }
                        StreamQuality::Original => StreamQuality::Original,
                    };
                    shell.set_stream_quality(quality, cx);
                },
                cx,
            ),
            cx,
        ))
    }

    fn render_normalization(&self, cx: &Context<Self>) -> AnyElement {
        row(
            NORMALIZATION_LABEL,
            Some(NORMALIZATION_DESCRIPTION),
            segmented(
                NORMALIZATIONS,
                self.settings.normalization.mode,
                |shell, mode, _, cx| {
                    let normalization = Normalization {
                        mode,
                        ..shell.settings.normalization
                    };
                    shell.set_normalization(normalization, cx);
                },
                cx,
            ),
            cx,
        )
    }

    fn render_preamp(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let normalization = self.settings.normalization;
        if normalization.mode == NormalizationMode::Off {
            return None;
        }
        Some(slider_row(
            PREAMP_LABEL,
            PREAMP_DESCRIPTION,
            PREAMP_ID,
            &self.controls.preamp,
            format!("{}{DECIBEL_SUFFIX}", normalization.preamp.value()),
            cx,
        ))
    }
}

fn slider_row(
    label: &'static str,
    description: &'static str,
    id: &'static str,
    slider: &Entity<SliderState>,
    value: String,
    cx: &Context<AppShell>,
) -> AnyElement {
    row(
        label,
        Some(description),
        div()
            .flex()
            .items_center()
            .gap(px(VOLUME_GAP))
            .child(
                div()
                    .id(id)
                    .test_support()
                    .w(px(VOLUME_WIDTH))
                    .child(render_line(slider, false, cx)),
            )
            .child(
                div()
                    .w(px(VOLUME_LABEL_WIDTH))
                    .text_size(px(VOLUME_LABEL_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(value),
            ),
        cx,
    )
}
