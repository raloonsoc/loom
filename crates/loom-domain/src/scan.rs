use crate::library::TrackCount;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanStatus {
    Idle { tracks: Option<TrackCount> },
    Scanning { scanned: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanPermission {
    Allowed,
    Denied,
}

impl ScanStatus {
    #[must_use]
    pub const fn is_scanning(self) -> bool {
        matches!(self, Self::Scanning { .. })
    }
}
