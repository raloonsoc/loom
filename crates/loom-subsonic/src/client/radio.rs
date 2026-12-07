use loom_domain::RadioStation;

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::RadioStationsPayload;

const RADIO_STATIONS_ENDPOINT: &str = "getInternetRadioStations";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// that do not serve internet radio, or the server sends an invalid
    /// identifier.
    pub fn radio_stations(&self) -> Result<Vec<RadioStation>, SubsonicError> {
        self.call::<RadioStationsPayload>(RADIO_STATIONS_ENDPOINT, &[])?
            .into_stations()
    }
}
