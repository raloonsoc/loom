use loom_domain::{
    AudioCodec, ChannelCount, DecodedFormat, StreamQuality, Surround, SurroundKind, TrackFormat,
};

const SEPARATOR: &str = " · ";
const SOURCE_PREFIX: &str = "from ";
const HERTZ_PER_TENTH_KILOHERTZ: u32 = 100;
const ATMOS_LABEL: &str = "Dolby Atmos";
const DOLBY_DIGITAL_PLUS_LABEL: &str = "Dolby Digital Plus";
const DOLBY_DIGITAL_LABEL: &str = "Dolby Digital";
const STEREO_CHANNELS: u8 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FormatBadge {
    pub(crate) playing: String,
    pub(crate) source: Option<String>,
}

pub(crate) fn format_badge(
    file: &TrackFormat,
    decoded: Option<DecodedFormat>,
    quality: StreamQuality,
) -> Option<FormatBadge> {
    let file_codec = file.suffix.as_deref().and_then(suffix_codec);
    if let Some(surround) = decoded.and_then(|decoded| decoded.surround) {
        return badge(describe_surround(file, file_codec, surround), None);
    }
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

fn describe_surround(
    file: &TrackFormat,
    codec: Option<AudioCodec>,
    surround: Surround,
) -> Vec<String> {
    let mut parts = match surround.kind {
        SurroundKind::Atmos => return vec![ATMOS_LABEL.to_owned()],
        SurroundKind::DolbyDigitalPlus => vec![DOLBY_DIGITAL_PLUS_LABEL.to_owned()],
        SurroundKind::DolbyDigital => vec![DOLBY_DIGITAL_LABEL.to_owned()],
        SurroundKind::Multichannel => describe_file(file, codec),
    };
    parts.extend(surround.channels.and_then(layout));
    parts
}

fn layout(channels: ChannelCount) -> Option<String> {
    match channels.count() {
        0..=STEREO_CHANNELS => None,
        6 => Some("5.1".to_owned()),
        7 => Some("6.1".to_owned()),
        8 => Some("7.1".to_owned()),
        count => Some(format!("{count} channels")),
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
            surround: None,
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
            surround: None,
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
            surround: None,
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

    #[test]
    fn names_surround_only_as_far_as_the_stream_proves_it() -> Result<(), Box<dyn Error>> {
        let dolby = TrackFormat {
            suffix: Some("eac3".to_owned()),
            ..TrackFormat::default()
        };
        let six = ChannelCount::try_from(6)?;
        let cases = [
            (&dolby, SurroundKind::Atmos, "Dolby Atmos"),
            (
                &dolby,
                SurroundKind::DolbyDigitalPlus,
                "Dolby Digital Plus · 5.1",
            ),
            (&dolby, SurroundKind::DolbyDigital, "Dolby Digital · 5.1"),
            (
                &hi_res_flac()?,
                SurroundKind::Multichannel,
                "FLAC · 24-bit · 96 kHz · 5.1",
            ),
        ];

        for (file, kind, expected) in cases {
            let decoded = DecodedFormat {
                surround: Some(Surround {
                    kind,
                    channels: Some(six),
                }),
                ..DecodedFormat::default()
            };
            assert_eq!(
                format_badge(file, Some(decoded), StreamQuality::Original),
                Some(playing(expected, None))
            );
        }
        Ok(())
    }
}
