use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Submission {
    NowPlaying,
    Played { started_at: SystemTime },
}
