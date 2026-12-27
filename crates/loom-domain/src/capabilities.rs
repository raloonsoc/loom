use std::collections::BTreeSet;
use std::str::FromStr;

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OpenSubsonicExtension {
    ApiKeyAuthentication,
    FormPost,
    GetPodcastEpisode,
    IndexBasedQueue,
    SongLyrics,
    TranscodeOffset,
    Transcoding,
    WordTimedLyrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("unknown OpenSubsonic extension")]
pub struct UnknownExtension;

impl FromStr for OpenSubsonicExtension {
    type Err = UnknownExtension;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "apiKeyAuthentication" => Ok(Self::ApiKeyAuthentication),
            "formPost" => Ok(Self::FormPost),
            "getPodcastEpisode" => Ok(Self::GetPodcastEpisode),
            "indexBasedQueue" => Ok(Self::IndexBasedQueue),
            "songLyrics" => Ok(Self::SongLyrics),
            "transcodeOffset" => Ok(Self::TranscodeOffset),
            "transcoding" => Ok(Self::Transcoding),
            _ => Err(UnknownExtension),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerCapabilities {
    extensions: BTreeSet<OpenSubsonicExtension>,
}

impl ServerCapabilities {
    #[must_use]
    pub fn supports(&self, extension: OpenSubsonicExtension) -> bool {
        self.extensions.contains(&extension)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }
}

impl FromIterator<OpenSubsonicExtension> for ServerCapabilities {
    fn from_iter<T: IntoIterator<Item = OpenSubsonicExtension>>(iter: T) -> Self {
        Self {
            extensions: iter.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use super::{OpenSubsonicExtension, ServerCapabilities};

    const NAMED_EXTENSIONS: [(&str, OpenSubsonicExtension); 7] = [
        (
            "apiKeyAuthentication",
            OpenSubsonicExtension::ApiKeyAuthentication,
        ),
        ("formPost", OpenSubsonicExtension::FormPost),
        (
            "getPodcastEpisode",
            OpenSubsonicExtension::GetPodcastEpisode,
        ),
        ("indexBasedQueue", OpenSubsonicExtension::IndexBasedQueue),
        ("songLyrics", OpenSubsonicExtension::SongLyrics),
        ("transcodeOffset", OpenSubsonicExtension::TranscodeOffset),
        ("transcoding", OpenSubsonicExtension::Transcoding),
    ];

    #[test]
    fn parses_every_known_extension_name() {
        for (name, expected) in NAMED_EXTENSIONS {
            assert_eq!(OpenSubsonicExtension::from_str(name), Ok(expected));
        }
    }

    #[test]
    fn rejects_unknown_extension_names() {
        assert!(OpenSubsonicExtension::from_str("futureExtension").is_err());
    }

    #[test]
    fn default_capabilities_support_no_extension() {
        let capabilities = ServerCapabilities::default();

        assert!(capabilities.is_empty());
        for (_, extension) in NAMED_EXTENSIONS {
            assert!(!capabilities.supports(extension));
        }
    }

    #[test]
    fn supports_exactly_the_extensions_it_was_built_from() {
        let capabilities = ServerCapabilities::from_iter([
            OpenSubsonicExtension::SongLyrics,
            OpenSubsonicExtension::TranscodeOffset,
        ]);

        assert!(!capabilities.is_empty());
        assert!(capabilities.supports(OpenSubsonicExtension::SongLyrics));
        assert!(capabilities.supports(OpenSubsonicExtension::TranscodeOffset));
        assert!(!capabilities.supports(OpenSubsonicExtension::Transcoding));
    }
}
