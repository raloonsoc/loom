use loom_domain::{Share, ShareId};
use serde::Deserialize;

use super::last_played;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
pub(crate) struct SharesPayload {
    shares: Option<Shares>,
}

#[derive(Debug, Deserialize)]
struct Shares {
    #[serde(default)]
    share: Vec<SharePayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SharePayload {
    id: String,
    url: String,
    description: Option<String>,
    created: Option<String>,
    expires: Option<String>,
    #[serde(default)]
    visit_count: u32,
}

impl SharesPayload {
    pub(crate) fn into_shares(self) -> Result<Vec<Share>, SubsonicError> {
        self.shares
            .into_iter()
            .flat_map(|shares| shares.share)
            .map(SharePayload::into_share)
            .collect()
    }

    pub(crate) fn into_created(self) -> Result<Option<Share>, SubsonicError> {
        Ok(self.into_shares()?.into_iter().next())
    }
}

impl SharePayload {
    fn into_share(self) -> Result<Share, SubsonicError> {
        Ok(Share {
            id: ShareId::try_from(self.id)?,
            url: self.url,
            description: self
                .description
                .filter(|description| !description.is_empty()),
            created: last_played(self.created.as_deref()),
            expires: last_played(self.expires.as_deref()),
            visits: self.visit_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::ShareId;

    use super::SharesPayload;
    use crate::parse_response;

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_shares.json");
    const CREATED: &str = include_str!("../../tests/fixtures/navidrome_create_share.json");
    const SHARE_URL: &str = "https://music.example.com/share/sh-blue";
    const VISITS: u32 = 3;

    #[test]
    fn reads_each_shares_link_and_visits() -> Result<(), Box<dyn std::error::Error>> {
        let shares = parse_response::<SharesPayload>(NAVIDROME)?.into_shares()?;

        let share = shares.first();
        assert_eq!(share.map(|share| share.url.as_str()), Some(SHARE_URL));
        assert_eq!(share.map(|share| share.visits), Some(VISITS));
        assert_eq!(
            share.and_then(|share| share.description.as_deref()),
            Some("Blue")
        );
        assert!(share.is_some_and(|share| share.expires.is_some()));
        Ok(())
    }

    #[test]
    fn a_created_share_is_the_single_share_returned() -> Result<(), Box<dyn std::error::Error>> {
        let share = parse_response::<SharesPayload>(CREATED)?.into_created()?;

        assert_eq!(
            share.as_ref().map(|share| share.id.clone()),
            Some(ShareId::try_from("sh-new")?)
        );
        assert_eq!(share.and_then(|share| share.description), None);
        Ok(())
    }
}
