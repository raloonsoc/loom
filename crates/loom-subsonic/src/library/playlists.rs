use std::time::Duration;

use loom_domain::{CoverArtId, Playlist, PlaylistDetail, PlaylistId, PlaylistVisibility, Track};
use serde::Deserialize;

use super::SongPayload;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct PlaylistsPayload {
    playlists: Option<Playlists>,
}

#[derive(Debug, Deserialize)]
struct Playlists {
    #[serde(default)]
    playlist: Vec<PlaylistHeader>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlaylistDetailPayload {
    playlist: PlaylistWithEntries,
}

#[derive(Debug, Deserialize)]
struct PlaylistWithEntries {
    #[serde(flatten)]
    header: PlaylistHeader,
    #[serde(default)]
    entry: Vec<SongPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlaylistHeader {
    id: String,
    name: String,
    owner: Option<String>,
    comment: Option<String>,
    #[serde(default)]
    song_count: u32,
    #[serde(default)]
    duration: u64,
    cover_art: Option<String>,
    #[serde(default)]
    public: bool,
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreatedPlaylistPayload {
    playlist: Option<PlaylistWithEntries>,
}

impl CreatedPlaylistPayload {
    pub(crate) fn into_detail(self) -> Result<Option<PlaylistDetail>, SubsonicError> {
        self.playlist
            .map(|playlist| PlaylistDetailPayload { playlist }.into_detail())
            .transpose()
    }
}

impl PlaylistsPayload {
    pub(crate) fn into_playlists(self) -> Result<Vec<Playlist>, SubsonicError> {
        let Some(playlists) = self.playlists else {
            return Ok(Vec::new());
        };

        playlists
            .playlist
            .into_iter()
            .map(Playlist::try_from)
            .collect()
    }
}

impl PlaylistDetailPayload {
    pub(crate) fn into_detail(self) -> Result<PlaylistDetail, SubsonicError> {
        let PlaylistWithEntries { header, entry } = self.playlist;

        Ok(PlaylistDetail {
            playlist: Playlist::try_from(header)?,
            tracks: entry
                .into_iter()
                .map(Track::try_from)
                .collect::<Result<_, _>>()?,
        })
    }
}

impl TryFrom<PlaylistHeader> for Playlist {
    type Error = SubsonicError;

    fn try_from(header: PlaylistHeader) -> Result<Self, Self::Error> {
        Ok(Self {
            id: PlaylistId::try_from(header.id)?,
            name: header.name,
            owner: header.owner,
            comment: header.comment,
            track_count: header.song_count,
            duration: Duration::from_secs(header.duration),
            cover_art: header.cover_art.map(CoverArtId::try_from).transpose()?,
            visibility: if header.public {
                PlaylistVisibility::Public
            } else {
                PlaylistVisibility::Private
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use loom_domain::{
        CoverArtId, Playlist, PlaylistDetail, PlaylistId, PlaylistVisibility, TrackId,
    };

    use super::{PlaylistDetailPayload, PlaylistsPayload};
    use crate::{SubsonicError, parse_response};

    const NAVIDROME_PLAYLISTS: &str =
        include_str!("../../tests/fixtures/navidrome_get_playlists.json");
    const NAVIDROME_WITH_REPEAT: &str =
        include_str!("../../tests/fixtures/navidrome_get_playlist_with_repeat.json");
    const GONIC_EMPTY: &str = include_str!("../../tests/fixtures/gonic_get_playlist_empty.json");
    const WITHOUT_PLAYLISTS: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn parse_list(fixture: &str) -> Result<Vec<Playlist>, SubsonicError> {
        parse_response::<PlaylistsPayload>(fixture)?.into_playlists()
    }

    fn parse_detail(fixture: &str) -> Result<PlaylistDetail, SubsonicError> {
        parse_response::<PlaylistDetailPayload>(fixture)?.into_detail()
    }

    #[test]
    fn parses_every_playlist_field_from_navidrome() -> Result<(), SubsonicError> {
        assert_eq!(
            parse_list(NAVIDROME_PLAYLISTS)?,
            vec![
                Playlist {
                    id: PlaylistId::try_from("pl-night-drive")?,
                    name: "Night drive".to_owned(),
                    owner: Some("alice".to_owned()),
                    comment: Some("Long roads".to_owned()),
                    track_count: 42,
                    duration: Duration::from_secs(9876),
                    cover_art: Some(CoverArtId::try_from("pl-night-drive_0")?),
                    visibility: PlaylistVisibility::Public,
                },
                Playlist {
                    id: PlaylistId::try_from("pl-deep-focus")?,
                    name: "Deep focus".to_owned(),
                    owner: Some("alice".to_owned()),
                    comment: None,
                    track_count: 0,
                    duration: Duration::ZERO,
                    cover_art: None,
                    visibility: PlaylistVisibility::Private,
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn keeps_a_repeated_track_in_its_playlist_position() -> Result<(), SubsonicError> {
        let detail = parse_detail(NAVIDROME_WITH_REPEAT)?;

        assert_eq!(
            detail
                .tracks
                .iter()
                .map(|track| track.id.clone())
                .collect::<Vec<_>>(),
            vec![
                TrackId::try_from("tr-a-case-of-you")?,
                TrackId::try_from("tr-all-i-want")?,
                TrackId::try_from("tr-a-case-of-you")?,
            ]
        );

        Ok(())
    }

    #[test]
    fn a_gonic_playlist_without_entries_or_owner_parses_empty() -> Result<(), SubsonicError> {
        let detail = parse_detail(GONIC_EMPTY)?;

        assert_eq!(detail.tracks, Vec::new());
        assert_eq!(detail.playlist.owner, None);
        assert_eq!(detail.playlist.visibility, PlaylistVisibility::Private);

        Ok(())
    }

    #[test]
    fn returns_no_playlists_when_the_key_is_missing() -> Result<(), SubsonicError> {
        assert_eq!(parse_list(WITHOUT_PLAYLISTS)?, Vec::new());

        Ok(())
    }
}
