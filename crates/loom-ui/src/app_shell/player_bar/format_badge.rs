use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, FontWeight, InteractiveElement, IntoElement, ParentElement, Styled, TestSupportExt, div,
    px,
};
use loom_domain::{AudioCodec, DecodedFormat, StreamQuality, Track, TrackFormat};

use super::PlayerBar;
use crate::app_shell::immersive::Immersion;
use crate::theme::{Veil, palette, veil};

pub(super) const FORMAT_BADGE_ID: &str = "now-playing-format";
const BADGE_TOP: f32 = 10.0;
const BADGE_HEIGHT: f32 = 22.0;
const BADGE_PADDING_X: f32 = 8.0;
const BADGE_RADIUS: f32 = 6.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const BADGE_GAP: f32 = 6.0;
const SEPARATOR: &str = " · ";
const SOURCE_PREFIX: &str = "from ";
const HERTZ_PER_TENTH_KILOHERTZ: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FormatBadge {
    pub(super) playing: String,
    pub(super) source: Option<String>,
}

impl PlayerBar {
    pub(super) fn render_format_badge(
        &self,
        track: &Track,
        immersion: Immersion,
        cx: &App,
    ) -> Option<impl IntoElement + use<>> {
        let played = self
            .stream_format
            .as_ref()
            .filter(|played| played.track == track.id);
        let quality = played.map_or(self.stream_quality, |played| played.quality);
        let badge = format_badge(&track.format, played.map(|played| played.format), quality)?;
        let theme = palette(cx);
        let surface = if immersion.backdrop {
            veil(theme, Veil::Faint)
        } else {
            theme.icon_surface
        };
        Some(
            div().pt(px(BADGE_TOP)).flex().child(
                div()
                    .id(FORMAT_BADGE_ID)
                    .test_support()
                    .h(px(BADGE_HEIGHT))
                    .px(px(BADGE_PADDING_X))
                    .flex()
                    .items_center()
                    .gap(px(BADGE_GAP))
                    .rounded(px(BADGE_RADIUS))
                    .bg(surface)
                    .text_size(px(BADGE_TEXT_SIZE))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.text)
                            .child(badge.playing),
                    )
                    .when_some(badge.source, |pill, source| {
                        pill.child(div().text_color(theme.muted_text).child(source))
                    }),
            ),
        )
    }
}

pub(super) fn format_badge(
    file: &TrackFormat,
    decoded: Option<DecodedFormat>,
    quality: StreamQuality,
) -> Option<FormatBadge> {
    let file_codec = file.suffix.as_deref().and_then(suffix_codec);
    let Some(decoded) = decoded.filter(|decoded| decoded.codec.is_some()) else {
        return badge(describe_file(file, file_codec), None);
    };
    if is_transcoded(file, file_codec, decoded, quality) {
        let mut parts = vec![decoded.codec.map_or_else(String::new, label)];
        parts.extend(quality.bitrate().map(|cap| format!("{} kbps", cap.kbps())));
        let source = file_codec
            .map(label)
            .or_else(|| file.suffix.as_deref().map(str::to_uppercase))
            .map(|source| format!("{SOURCE_PREFIX}{source}"));
        return badge(parts, source);
    }
    badge(describe_decoded(file, decoded), None)
}

fn badge(parts: Vec<String>, source: Option<String>) -> Option<FormatBadge> {
    let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    (!parts.is_empty()).then(|| FormatBadge {
        playing: parts.join(SEPARATOR),
        source,
    })
}

fn is_transcoded(
    file: &TrackFormat,
    file_codec: Option<AudioCodec>,
    decoded: DecodedFormat,
    quality: StreamQuality,
) -> bool {
    let codec_changed = match (file_codec, decoded.codec) {
        (Some(file_codec), Some(decoded_codec)) => !same_family(file_codec, decoded_codec),
        _ => false,
    };
    let over_cap = match (file.bit_rate, quality.bitrate()) {
        (Some(file_rate), Some(cap)) => file_rate > cap,
        _ => false,
    };
    codec_changed || over_cap
}

fn same_family(file: AudioCodec, decoded: AudioCodec) -> bool {
    let mp4 = |codec| matches!(codec, AudioCodec::Aac | AudioCodec::Alac);
    file == decoded || (mp4(file) && mp4(decoded))
}

fn describe_decoded(file: &TrackFormat, decoded: DecodedFormat) -> Vec<String> {
    let Some(codec) = decoded.codec else {
        return Vec::new();
    };
    let detail = TrackFormat {
        bit_depth: decoded.bit_depth.or(file.bit_depth),
        sample_rate: decoded.sample_rate.or(file.sample_rate),
        ..file.clone()
    };
    describe(label(codec), is_lossless(codec), &detail)
}

fn describe_file(file: &TrackFormat, codec: Option<AudioCodec>) -> Vec<String> {
    match (codec, file.suffix.as_deref()) {
        (Some(codec), _) => describe(label(codec), is_lossless(codec), file),
        (None, Some(suffix)) => describe(suffix.to_uppercase(), false, file),
        (None, None) => Vec::new(),
    }
}

fn describe(name: String, lossless: bool, format: &TrackFormat) -> Vec<String> {
    let mut parts = vec![name];
    if lossless {
        parts.extend(
            format
                .bit_depth
                .map(|depth| format!("{}-bit", depth.bits())),
        );
        parts.extend(format.sample_rate.map(|rate| {
            let tenths = rate.kilohertz_fraction() / HERTZ_PER_TENTH_KILOHERTZ;
            if tenths == 0 {
                format!("{} kHz", rate.whole_kilohertz())
            } else {
                format!("{}.{tenths} kHz", rate.whole_kilohertz())
            }
        }));
    } else {
        parts.extend(format.bit_rate.map(|rate| format!("{} kbps", rate.kbps())));
    }
    parts
}

const fn is_lossless(codec: AudioCodec) -> bool {
    matches!(codec, AudioCodec::Flac | AudioCodec::Alac | AudioCodec::Pcm)
}

fn label(codec: AudioCodec) -> String {
    match codec {
        AudioCodec::Mp3 => "MP3",
        AudioCodec::Flac => "FLAC",
        AudioCodec::Aac => "AAC",
        AudioCodec::Alac => "ALAC",
        AudioCodec::Vorbis => "Vorbis",
        AudioCodec::Opus => "Opus",
        AudioCodec::Pcm => "PCM",
    }
    .to_owned()
}

fn suffix_codec(suffix: &str) -> Option<AudioCodec> {
    match suffix.to_ascii_lowercase().as_str() {
        "mp3" => Some(AudioCodec::Mp3),
        "flac" => Some(AudioCodec::Flac),
        "opus" => Some(AudioCodec::Opus),
        "ogg" | "oga" => Some(AudioCodec::Vorbis),
        "m4a" | "mp4" | "aac" => Some(AudioCodec::Aac),
        "alac" => Some(AudioCodec::Alac),
        "wav" | "aif" | "aiff" => Some(AudioCodec::Pcm),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use loom_domain::{BitDepth, Bitrate, Hertz, StreamFormat};

    use super::*;

    fn hi_res_flac() -> Result<TrackFormat, Box<dyn Error>> {
        Ok(TrackFormat {
            suffix: Some("flac".to_owned()),
            bit_rate: Some(Bitrate::try_from(2_800)?),
            bit_depth: Some(BitDepth::try_from(24)?),
            sample_rate: Some(Hertz::try_from(96_000)?),
            channels: None,
        })
    }

    fn decoded_flac() -> Result<DecodedFormat, Box<dyn Error>> {
        Ok(DecodedFormat {
            codec: Some(AudioCodec::Flac),
            sample_rate: Some(Hertz::try_from(96_000)?),
            bit_depth: Some(BitDepth::try_from(24)?),
        })
    }

    fn opus_cap() -> StreamQuality {
        StreamQuality::Capped {
            bitrate: Bitrate::KBPS_128,
            format: StreamFormat::Opus,
        }
    }

    fn playing(text: &str, source: Option<&str>) -> FormatBadge {
        FormatBadge {
            playing: text.to_owned(),
            source: source.map(str::to_owned),
        }
    }

    #[test]
    fn shows_depth_and_rate_of_an_untouched_lossless_file() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            format_badge(
                &hi_res_flac()?,
                Some(decoded_flac()?),
                StreamQuality::Original
            ),
            Some(playing("FLAC · 24-bit · 96 kHz", None))
        );
        Ok(())
    }

    #[test]
    fn shows_the_transcode_and_where_it_comes_from() -> Result<(), Box<dyn Error>> {
        let decoded = DecodedFormat {
            codec: Some(AudioCodec::Opus),
            sample_rate: Some(Hertz::try_from(48_000)?),
            bit_depth: None,
        };

        assert_eq!(
            format_badge(&hi_res_flac()?, Some(decoded), opus_cap()),
            Some(playing("Opus · 128 kbps", Some("from FLAC")))
        );
        Ok(())
    }

    #[test]
    fn a_file_already_under_the_cap_is_shown_as_it_is() -> Result<(), Box<dyn Error>> {
        let file = TrackFormat {
            suffix: Some("mp3".to_owned()),
            bit_rate: Some(Bitrate::try_from(96)?),
            ..TrackFormat::default()
        };
        let decoded = DecodedFormat {
            codec: Some(AudioCodec::Mp3),
            ..DecodedFormat::default()
        };

        assert_eq!(
            format_badge(&file, Some(decoded), opus_cap()),
            Some(playing("MP3 · 96 kbps", None))
        );
        Ok(())
    }

    #[test]
    fn a_same_codec_file_above_the_cap_is_a_transcode() {
        let file = TrackFormat {
            suffix: Some("mp3".to_owned()),
            bit_rate: Some(Bitrate::KBPS_320),
            ..TrackFormat::default()
        };
        let decoded = DecodedFormat {
            codec: Some(AudioCodec::Mp3),
            ..DecodedFormat::default()
        };
        let mp3_cap = StreamQuality::Capped {
            bitrate: Bitrate::KBPS_128,
            format: StreamFormat::Mp3,
        };

        assert_eq!(
            format_badge(&file, Some(decoded), mp3_cap),
            Some(playing("MP3 · 128 kbps", Some("from MP3")))
        );
    }

    #[test]
    fn falls_back_to_the_file_before_the_stream_opens() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            format_badge(&hi_res_flac()?, None, StreamQuality::Original),
            Some(playing("FLAC · 24-bit · 96 kHz", None))
        );
        Ok(())
    }

    #[test]
    fn shows_a_cd_sample_rate_with_its_decimal() -> Result<(), Box<dyn Error>> {
        let decoded = DecodedFormat {
            codec: Some(AudioCodec::Flac),
            sample_rate: Some(Hertz::try_from(44_100)?),
            bit_depth: Some(BitDepth::try_from(16)?),
        };

        assert_eq!(
            format_badge(
                &TrackFormat::default(),
                Some(decoded),
                StreamQuality::Original
            ),
            Some(playing("FLAC · 16-bit · 44.1 kHz", None))
        );
        Ok(())
    }

    #[test]
    fn shows_only_what_is_known_and_never_zero() {
        let file = TrackFormat {
            suffix: Some("flac".to_owned()),
            ..TrackFormat::default()
        };

        assert_eq!(
            format_badge(&file, None, StreamQuality::Original),
            Some(playing("FLAC", None))
        );
        assert_eq!(
            format_badge(&TrackFormat::default(), None, StreamQuality::Original),
            None
        );
    }
}
