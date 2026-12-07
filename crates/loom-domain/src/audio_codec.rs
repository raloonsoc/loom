#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AudioCodec {
    Mp3,
    Flac,
    Aac,
    Alac,
    Vorbis,
    Opus,
    Pcm,
}

impl AudioCodec {
    pub const ALL: [Self; 7] = [
        Self::Mp3,
        Self::Flac,
        Self::Aac,
        Self::Alac,
        Self::Vorbis,
        Self::Opus,
        Self::Pcm,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Flac => "flac",
            Self::Aac => "aac",
            Self::Alac => "alac",
            Self::Vorbis => "vorbis",
            Self::Opus => "opus",
            Self::Pcm => "pcm",
        }
    }
}
