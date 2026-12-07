use std::num::NonZeroU64;

use loom_domain::{ScanPermission, ScanStatus, TrackCount};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScanStatusPayload {
    scan_status: Option<ScanStatusBody>,
}

#[derive(Debug, Deserialize)]
struct ScanStatusBody {
    #[serde(default)]
    scanning: bool,
    count: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UserPayload {
    user: UserBody,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserBody {
    #[serde(default)]
    admin_role: bool,
    #[serde(default)]
    scanning_role: bool,
}

impl ScanStatusPayload {
    pub(crate) fn into_track_count(self) -> Option<TrackCount> {
        NonZeroU64::new(self.scan_status?.count?).map(TrackCount)
    }

    pub(crate) fn into_status(self) -> ScanStatus {
        let Some(body) = self.scan_status else {
            return ScanStatus::Idle { tracks: None };
        };
        if body.scanning {
            return ScanStatus::Scanning {
                scanned: body.count.unwrap_or_default(),
            };
        }
        ScanStatus::Idle {
            tracks: body.count.and_then(NonZeroU64::new).map(TrackCount),
        }
    }
}

impl UserPayload {
    pub(crate) const fn into_permission(self) -> ScanPermission {
        if self.user.admin_role || self.user.scanning_role {
            ScanPermission::Allowed
        } else {
            ScanPermission::Denied
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use loom_domain::{ScanPermission, ScanStatus, TrackCount};

    use super::{ScanStatusPayload, UserPayload};
    use crate::{SubsonicError, parse_response};

    const NAVIDROME: &str = include_str!("../../tests/fixtures/navidrome_get_scan_status.json");
    const WITHOUT_COUNT: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","scanStatus":{"scanning":true}}}"#;
    const ZERO_COUNT: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","scanStatus":{"scanning":false,"count":0}}}"#;
    const ADMIN: &str = include_str!("../../tests/fixtures/navidrome_get_user_admin.json");
    const LISTENER: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1","user":{"username":"guest","adminRole":false,"scanningRole":false}}}"#;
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
    fn a_running_scan_reports_the_files_scanned_so_far() -> Result<(), SubsonicError> {
        let status = parse_response::<ScanStatusPayload>(WITHOUT_COUNT)?.into_status();
        let finished = parse_response::<ScanStatusPayload>(NAVIDROME)?.into_status();

        assert_eq!(status, ScanStatus::Scanning { scanned: 0 });
        assert_eq!(
            finished,
            ScanStatus::Idle {
                tracks: NonZeroU64::new(12_482).map(TrackCount)
            }
        );
        Ok(())
    }

    #[test]
    fn only_admins_and_scanners_may_start_a_scan() -> Result<(), SubsonicError> {
        assert_eq!(
            parse_response::<UserPayload>(ADMIN)?.into_permission(),
            ScanPermission::Allowed
        );
        assert_eq!(
            parse_response::<UserPayload>(LISTENER)?.into_permission(),
            ScanPermission::Denied
        );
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
