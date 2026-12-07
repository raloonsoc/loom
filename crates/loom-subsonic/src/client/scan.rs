use loom_domain::{ScanPermission, ScanStatus};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{ScanStatusPayload, UserPayload};

const SCAN_STATUS_ENDPOINT: &str = "getScanStatus";
const START_SCAN_ENDPOINT: &str = "startScan";
const USER_ENDPOINT: &str = "getUser";
const USERNAME_PARAM: &str = "username";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// that do not implement `getScanStatus`.
    pub fn scan_status(&self) -> Result<ScanStatus, SubsonicError> {
        Ok(self
            .call::<ScanStatusPayload>(SCAN_STATUS_ENDPOINT, &[])?
            .into_status())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including when the
    /// user is not allowed to scan.
    pub fn start_scan(&self) -> Result<ScanStatus, SubsonicError> {
        Ok(self
            .call::<ScanStatusPayload>(START_SCAN_ENDPOINT, &[])?
            .into_status())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the user's roles cannot be fetched.
    pub fn scan_permission(&self) -> Result<ScanPermission, SubsonicError> {
        let username = self.username()?;
        Ok(self
            .call::<UserPayload>(USER_ENDPOINT, &[(USERNAME_PARAM, username.as_str())])?
            .into_permission())
    }
}
