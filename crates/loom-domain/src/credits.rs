use crate::id::ArtistId;

const NAME_SEPARATOR: &str = ", ";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreditedArtist {
    pub id: Option<ArtistId>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct ArtistCredits {
    pub display: Option<String>,
    pub artists: Vec<CreditedArtist>,
}

impl ArtistCredits {
    #[must_use]
    pub fn new(display: Option<String>, artists: Vec<CreditedArtist>) -> Self {
        let display = display
            .filter(|display| !display.trim().is_empty())
            .or_else(|| joined_names(&artists));
        Self { display, artists }
    }

    #[must_use]
    pub fn primary_id(&self) -> Option<&ArtistId> {
        self.artists.iter().find_map(|artist| artist.id.as_ref())
    }

    #[must_use]
    pub fn segments(&self) -> Vec<CreditSegment<'_>> {
        let Some(display) = self.display.as_deref() else {
            return Vec::new();
        };
        if self.artists.is_empty() {
            return vec![CreditSegment::Text(display)];
        }
        self.segments_within(display)
            .unwrap_or_else(|| self.separated_segments())
    }

    fn segments_within<'a>(&'a self, display: &'a str) -> Option<Vec<CreditSegment<'a>>> {
        let mut segments = Vec::new();
        let mut rest = display;
        for artist in &self.artists {
            let name = artist.name.as_str();
            if name.is_empty() {
                return None;
            }
            let start = rest.find(name)?;
            let (before, from_name) = rest.split_at(start);
            if !before.is_empty() {
                segments.push(CreditSegment::Text(before));
            }
            let (text, after) = from_name.split_at(name.len());
            segments.push(CreditSegment::Artist { artist, text });
            rest = after;
        }
        if !rest.is_empty() {
            segments.push(CreditSegment::Text(rest));
        }
        Some(segments)
    }

    fn separated_segments(&self) -> Vec<CreditSegment<'_>> {
        let mut segments = Vec::new();
        for (position, artist) in self.artists.iter().enumerate() {
            if position > 0 {
                segments.push(CreditSegment::Text(NAME_SEPARATOR));
            }
            segments.push(CreditSegment::Artist {
                artist,
                text: &artist.name,
            });
        }
        segments
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreditSegment<'a> {
    Text(&'a str),
    Artist {
        artist: &'a CreditedArtist,
        text: &'a str,
    },
}

impl From<CreditedArtist> for ArtistCredits {
    fn from(artist: CreditedArtist) -> Self {
        Self::new(None, vec![artist])
    }
}

fn joined_names(artists: &[CreditedArtist]) -> Option<String> {
    if artists.is_empty() {
        return None;
    }
    let names: Vec<&str> = artists.iter().map(|artist| artist.name.as_str()).collect();
    Some(names.join(NAME_SEPARATOR))
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ContributorRole {
    Composer,
    Lyricist,
    Arranger,
    Conductor,
    Producer,
    Engineer,
    Mixer,
    Remixer,
    DjMixer,
    Performer,
    Director,
    Other(String),
}

impl AsRef<str> for ContributorRole {
    fn as_ref(&self) -> &str {
        match self {
            Self::Composer => "composer",
            Self::Lyricist => "lyricist",
            Self::Arranger => "arranger",
            Self::Conductor => "conductor",
            Self::Producer => "producer",
            Self::Engineer => "engineer",
            Self::Mixer => "mixer",
            Self::Remixer => "remixer",
            Self::DjMixer => "djmixer",
            Self::Performer => "performer",
            Self::Director => "director",
            Self::Other(role) => role,
        }
    }
}

impl From<&str> for ContributorRole {
    fn from(role: &str) -> Self {
        match role.to_ascii_lowercase().as_str() {
            "composer" => Self::Composer,
            "lyricist" => Self::Lyricist,
            "arranger" => Self::Arranger,
            "conductor" => Self::Conductor,
            "producer" => Self::Producer,
            "engineer" => Self::Engineer,
            "mixer" => Self::Mixer,
            "remixer" => Self::Remixer,
            "djmixer" => Self::DjMixer,
            "performer" => Self::Performer,
            "director" => Self::Director,
            _ => Self::Other(role.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Contributor {
    pub role: ContributorRole,
    pub sub_role: Option<String>,
    pub artist: CreditedArtist,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artist(name: &str, id: Option<&str>) -> CreditedArtist {
        CreditedArtist {
            id: id.and_then(|id| ArtistId::try_from(id).ok()),
            name: name.to_owned(),
        }
    }

    #[test]
    fn falls_back_to_the_joined_names_when_the_server_sends_no_display_text() {
        let credits = ArtistCredits::new(
            None,
            vec![artist("Tony Bennett", None), artist("Diana Krall", None)],
        );

        assert_eq!(
            credits.display.as_deref(),
            Some("Tony Bennett, Diana Krall")
        );
    }

    #[test]
    fn keeps_the_display_text_the_server_sends() {
        let credits = ArtistCredits::new(
            Some("Tony Bennett & Diana Krall".to_owned()),
            vec![artist("Tony Bennett", None), artist("Diana Krall", None)],
        );

        assert_eq!(
            credits.display.as_deref(),
            Some("Tony Bennett & Diana Krall")
        );
    }

    #[test]
    fn has_no_display_text_without_artists() {
        assert_eq!(
            ArtistCredits::new(Some(" ".to_owned()), Vec::new()).display,
            None
        );
    }

    #[test]
    fn primary_id_skips_artists_without_an_id() {
        let credits = ArtistCredits::new(
            None,
            vec![
                artist("Unknown", None),
                artist("Diana Krall", Some("ar-krall")),
            ],
        );

        assert_eq!(credits.primary_id().map(AsRef::as_ref), Some("ar-krall"));
    }

    fn duet(display: &str) -> ArtistCredits {
        ArtistCredits::new(
            Some(display.to_owned()),
            vec![
                artist("Tony Bennett", Some("ar-bennett")),
                artist("Diana Krall", Some("ar-krall")),
            ],
        )
    }

    #[test]
    fn links_each_artist_inside_the_display_text() {
        let credits = duet("Tony Bennett & Diana Krall");

        assert_eq!(
            credits.segments(),
            vec![
                CreditSegment::Artist {
                    artist: &credits.artists[0],
                    text: "Tony Bennett",
                },
                CreditSegment::Text(" & "),
                CreditSegment::Artist {
                    artist: &credits.artists[1],
                    text: "Diana Krall",
                },
            ]
        );
    }

    #[test]
    fn keeps_the_text_around_the_artist_names() {
        let credits = duet("Tony Bennett feat. Diana Krall (live)");

        assert_eq!(
            credits.segments()[1..],
            [
                CreditSegment::Text(" feat. "),
                CreditSegment::Artist {
                    artist: &credits.artists[1],
                    text: "Diana Krall",
                },
                CreditSegment::Text(" (live)"),
            ]
        );
    }

    #[test]
    fn separates_the_names_when_the_display_text_omits_an_artist() {
        let credits = duet("Bennett & Krall");

        assert_eq!(
            credits.segments(),
            vec![
                CreditSegment::Artist {
                    artist: &credits.artists[0],
                    text: "Tony Bennett",
                },
                CreditSegment::Text(", "),
                CreditSegment::Artist {
                    artist: &credits.artists[1],
                    text: "Diana Krall",
                },
            ]
        );
    }

    #[test]
    fn shows_the_display_text_alone_without_credited_artists() {
        let credits = ArtistCredits {
            display: Some("Various Artists".to_owned()),
            artists: Vec::new(),
        };

        assert_eq!(
            credits.segments(),
            vec![CreditSegment::Text("Various Artists")]
        );
        assert_eq!(ArtistCredits::default().segments(), Vec::new());
    }

    #[test]
    fn reads_known_contributor_roles_regardless_of_case() {
        assert_eq!(ContributorRole::from("Composer"), ContributorRole::Composer);
        assert_eq!(ContributorRole::from("djmixer"), ContributorRole::DjMixer);
        assert_eq!(
            ContributorRole::from("orchestra"),
            ContributorRole::Other("orchestra".to_owned())
        );
    }
}
