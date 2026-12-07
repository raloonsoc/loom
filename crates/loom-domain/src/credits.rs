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
