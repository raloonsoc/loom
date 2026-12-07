use std::fmt;
use std::str::FromStr;

use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdError {
    #[error("identifier must not be empty")]
    Empty,
}

macro_rules! define_id {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl TryFrom<String> for $name {
            type Error = IdError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                if value.trim().is_empty() {
                    return Err(IdError::Empty);
                }

                Ok(Self(value))
            }
        }

        impl TryFrom<&str> for $name {
            type Error = IdError;

            fn try_from(value: &str) -> Result<Self, Self::Error> {
                Self::try_from(value.to_owned())
            }
        }

        impl FromStr for $name {
            type Err = IdError;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                Self::try_from(value)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }
    };
}

define_id!(TrackId);
define_id!(AlbumId);
define_id!(ArtistId);
define_id!(PlaylistId);
define_id!(ServerId);
define_id!(CoverArtId);
define_id!(OutputDeviceId);
define_id!(MusicFolderId);
define_id!(DirectoryId);
define_id!(RadioStationId);
define_id!(PodcastChannelId);
define_id!(PodcastEpisodeId);
define_id!(ShareId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_track_id() {
        assert_eq!(TrackId::try_from(""), Err(IdError::Empty));
    }

    #[test]
    fn rejects_whitespace_only_track_id() {
        assert_eq!(TrackId::try_from(" \t\n "), Err(IdError::Empty));
    }

    #[test]
    fn rejects_empty_album_id() {
        assert_eq!(AlbumId::try_from(String::new()), Err(IdError::Empty));
    }

    #[test]
    fn accepts_valid_id_and_displays_it_unchanged() -> Result<(), IdError> {
        let id = TrackId::try_from("track-42")?;

        assert_eq!(id.to_string(), "track-42");
        assert_eq!(id.as_ref(), "track-42");

        Ok(())
    }

    #[test]
    fn from_str_and_try_from_agree() -> Result<(), IdError> {
        let parsed: PlaylistId = "playlist-7".parse()?;
        let converted = PlaylistId::try_from("playlist-7")?;

        assert_eq!(parsed, converted);
        assert_eq!("".parse::<ServerId>(), Err(IdError::Empty));

        Ok(())
    }
}
