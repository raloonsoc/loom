use std::num::NonZeroU64;

use loom_domain::TrackCount;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScanStatusPayload {
    scan_status: Option<ScanStatus>,
}

#[derive(Debug, Deserialize)]
struct ScanStatus {
    count: Option<u64>,
}

impl ScanStatusPayload {
    pub(crate) fn into_track_count(self) -> Option<TrackCount> {
        NonZeroU64::new(self.scan_status?.count?).map(TrackCount)
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use loom_domain::TrackCount;

    use super::ScanStatusPayload;
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_scan_status.json");
    const WITHOUT_COUNT: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","scanStatus":{"scanning":true}}}"#;
    const ZERO_COUNT: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","scanStatus":{"scanning":false,"count":0}}}"#;
    const WITHOUT_STATUS: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn parse(fixture: &str) -> Result<Option<TrackCount>, SubsonicError> {
        Ok(parse_response::<ScanStatusPayload>(fixture)?.into_track_count())
    }

    #[test]
    fn reads_the_track_count_from_navidrome() -> Result<(), SubsonicError> {
        assert_eq!(parse(NAVIDROME)?, NonZeroU64::new(12_482).map(TrackCount));

        Ok(())
    }

    #[test]
    fn a_missing_or_zero_count_is_unknown() -> Result<(), SubsonicError> {
        assert_eq!(parse(WITHOUT_COUNT)?, None);
        assert_eq!(parse(ZERO_COUNT)?, None);
        assert_eq!(parse(WITHOUT_STATUS)?, None);

        Ok(())
    }
}
