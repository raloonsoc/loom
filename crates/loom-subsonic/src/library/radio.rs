use loom_domain::{RadioStation, RadioStationId, StationUrl};
use serde::Deserialize;

use super::WireId;
use crate::SubsonicError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RadioStationsPayload {
    internet_radio_stations: Option<RadioStations>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadioStations {
    #[serde(default)]
    internet_radio_station: Vec<RadioStationPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadioStationPayload {
    id: WireId,
    name: String,
    stream_url: String,
    home_page_url: Option<String>,
}

impl RadioStationsPayload {
    pub(crate) fn into_stations(self) -> Result<Vec<RadioStation>, SubsonicError> {
        let stations = self
            .internet_radio_stations
            .into_iter()
            .flat_map(|stations| stations.internet_radio_station);
        let mut playable = Vec::new();
        for station in stations {
            let id = RadioStationId::try_from(String::from(station.id))?;
            let Ok(stream_url) = StationUrl::try_from(station.stream_url) else {
                tracing::warn!(station_id = %id, "skipping a radio station with an unplayable URL");
                continue;
            };
            playable.push(RadioStation {
                id,
                name: station.name,
                stream_url,
                homepage: station.home_page_url.filter(|url| !url.is_empty()),
            });
        }
        Ok(playable)
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::RadioStation;

    use super::RadioStationsPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str =
        include_str!("../../tests/fixtures/navidrome_get_internet_radio_stations.json");
    const GONIC_EMPTY: &str =
        include_str!("../../tests/fixtures/gonic_get_internet_radio_stations_empty.json");

    fn parse(fixture: &str) -> Result<Vec<RadioStation>, SubsonicError> {
        parse_response::<RadioStationsPayload>(fixture)?.into_stations()
    }

    #[test]
    fn reads_playable_stations_and_skips_unplayable_urls() -> Result<(), SubsonicError> {
        let stations = parse(NAVIDROME)?;

        let names = stations
            .iter()
            .map(|station| (station.name.as_str(), station.stream_url.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                ("Jazz FM", "https://ice.example.com/jazz.pls"),
                ("News Radio", "http://news.example.com:8000/live.mp3"),
            ]
        );
        assert_eq!(
            stations
                .first()
                .and_then(|station| station.homepage.as_deref()),
            Some("https://jazz.example.com")
        );

        Ok(())
    }

    #[test]
    fn a_server_without_stations_lists_none() -> Result<(), SubsonicError> {
        assert_eq!(parse(GONIC_EMPTY)?, Vec::new());

        Ok(())
    }
}
