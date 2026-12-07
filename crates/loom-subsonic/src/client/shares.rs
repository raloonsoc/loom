use loom_domain::{Share, ShareTarget};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::SharesPayload;

const SHARES_ENDPOINT: &str = "getShares";
const CREATE_SHARE_ENDPOINT: &str = "createShare";
const ID_PARAM: &str = "id";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// with sharing turned off, or the server sends an invalid identifier.
    pub fn shares(&self) -> Result<Vec<Share>, SubsonicError> {
        self.call::<SharesPayload>(SHARES_ENDPOINT, &[])?
            .into_shares()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn create_share(&self, target: &ShareTarget) -> Result<Option<Share>, SubsonicError> {
        self.call::<SharesPayload>(CREATE_SHARE_ENDPOINT, &[(ID_PARAM, target.as_ref())])?
            .into_created()
    }
}
