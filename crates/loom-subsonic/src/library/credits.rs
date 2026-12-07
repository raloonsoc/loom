use loom_domain::{ArtistCredits, ArtistId, Contributor, ContributorRole, CreditedArtist};
use serde::Deserialize;

use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct CreditedArtistPayload {
    id: Option<String>,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ContributorPayload {
    role: String,
    sub_role: Option<String>,
    artist: CreditedArtistPayload,
}

impl TryFrom<CreditedArtistPayload> for CreditedArtist {
    type Error = SubsonicError;

    fn try_from(payload: CreditedArtistPayload) -> Result<Self, Self::Error> {
        Ok(Self {
            id: artist_id(payload.id)?,
            name: payload.name,
        })
    }
}

impl TryFrom<ContributorPayload> for Contributor {
    type Error = SubsonicError;

    fn try_from(payload: ContributorPayload) -> Result<Self, Self::Error> {
        Ok(Self {
            role: ContributorRole::from(payload.role.as_str()),
            sub_role: payload.sub_role.filter(|sub_role| !sub_role.is_empty()),
            artist: CreditedArtist::try_from(payload.artist)?,
        })
    }
}

pub(crate) struct ClassicArtist {
    pub(crate) name: Option<String>,
    pub(crate) id: Option<String>,
}

pub(crate) fn artist_credits(
    display: Option<String>,
    artists: Vec<CreditedArtistPayload>,
    classic: ClassicArtist,
) -> Result<ArtistCredits, SubsonicError> {
    let credited = artists
        .into_iter()
        .map(CreditedArtist::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    if !credited.is_empty() {
        return Ok(ArtistCredits::new(display.or(classic.name), credited));
    }
    let Some(name) = classic.name.filter(|name| !name.is_empty()) else {
        return Ok(ArtistCredits::default());
    };
    let artist = CreditedArtist {
        id: artist_id(classic.id)?,
        name,
    };
    Ok(ArtistCredits::new(display, vec![artist]))
}

pub(crate) fn contributors(
    payloads: Vec<ContributorPayload>,
) -> Result<Vec<Contributor>, SubsonicError> {
    payloads.into_iter().map(Contributor::try_from).collect()
}

fn artist_id(id: Option<String>) -> Result<Option<ArtistId>, SubsonicError> {
    Ok(id
        .filter(|id| !id.trim().is_empty())
        .map(ArtistId::try_from)
        .transpose()?)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use loom_domain::{AlbumDetail, ArtistId, Contributor, ContributorRole, CreditedArtist};

    use crate::library::AlbumDetailPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str =
        include_str!("../../tests/fixtures/navidrome_get_album_with_credits.json");
    const GONIC: &str = include_str!("../../tests/fixtures/gonic_get_album.json");
    const WITHOUT_ARTIST: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","album":{"id":"al-1","name":"One","song":[{"id":"tr-1","title":"Loud"}]}}}"#;

    fn parse(fixture: &str) -> Result<AlbumDetail, SubsonicError> {
        parse_response::<AlbumDetailPayload>(fixture)?.into_detail()
    }

    fn credited(id: &str, name: &str) -> Result<CreditedArtist, Box<dyn Error>> {
        Ok(CreditedArtist {
            id: Some(ArtistId::try_from(id)?),
            name: name.to_owned(),
        })
    }

    #[test]
    fn credits_every_artist_a_navidrome_track_lists() -> Result<(), Box<dyn Error>> {
        let detail = parse(NAVIDROME)?;
        let duet = vec![
            credited("ar-tony-bennett", "Tony Bennett")?,
            credited("ar-diana-krall", "Diana Krall")?,
        ];
        let track = &detail.tracks[0];

        assert_eq!(track.artists.artists, duet);
        assert_eq!(
            track.artists.display.as_deref(),
            Some("Tony Bennett & Diana Krall")
        );
        assert_eq!(track.album_artists.artists, duet);
        assert_eq!(detail.album.artists.artists, duet);
        assert_eq!(
            detail.album.artists.display.as_deref(),
            Some("Tony Bennett & Diana Krall")
        );

        Ok(())
    }

    #[test]
    fn reads_the_contributors_and_their_roles() -> Result<(), Box<dyn Error>> {
        let detail = parse(NAVIDROME)?;

        assert_eq!(
            detail.tracks[0].contributors,
            vec![
                Contributor {
                    role: ContributorRole::Composer,
                    sub_role: None,
                    artist: credited("ar-george-gershwin", "George Gershwin")?,
                },
                Contributor {
                    role: ContributorRole::Performer,
                    sub_role: Some("piano".to_owned()),
                    artist: credited("ar-bill-charlap", "Bill Charlap")?,
                },
            ]
        );

        Ok(())
    }

    #[test]
    fn falls_back_to_the_single_classic_artist_on_gonic() -> Result<(), Box<dyn Error>> {
        let detail = parse(GONIC)?;
        let massive_attack = vec![credited("artist-1", "Massive Attack")?];

        assert_eq!(detail.tracks[0].artists.artists, massive_attack);
        assert_eq!(
            detail.tracks[0].artists.display.as_deref(),
            Some("Massive Attack")
        );
        assert_eq!(detail.album.artists.artists, massive_attack);
        assert_eq!(detail.tracks[0].album_artists.artists, []);
        assert_eq!(detail.tracks[0].contributors, []);

        Ok(())
    }

    #[test]
    fn leaves_the_credits_empty_when_no_artist_is_known() -> Result<(), SubsonicError> {
        let track = parse(WITHOUT_ARTIST)?.tracks.remove(0);

        assert_eq!(track.artists.artists, []);
        assert_eq!(track.artists.display, None);

        Ok(())
    }
}
